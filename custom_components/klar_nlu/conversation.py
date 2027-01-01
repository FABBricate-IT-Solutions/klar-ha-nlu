from __future__ import annotations

import asyncio
import logging
from dataclasses import replace
from typing import Any

import aiohttp
from homeassistant.components import conversation
from homeassistant.components.conversation import (
    ChatLog,
    ConversationEntity,
    ConversationInput,
    ConversationResult,
)
from homeassistant.components.homeassistant.exposed_entities import (
    async_should_expose,
)
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant
from homeassistant.helpers import intent
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.helpers import device_registry
from homeassistant.helpers.device_registry import DeviceInfo
from homeassistant.helpers.entity_platform import AddEntitiesCallback

from .addon_host import async_refresh_klar_hosts
from .const import (
    CONF_ALLOW_LLM_TOOLS,
    CONF_ASSIST_FILTER,
    CONF_CALENDAR_LLM,
    CONF_LANGUAGES,
    CONF_NLU_RAG,
    CONF_PERSONALITY,
    CONF_QUIET_ACK,
    CONF_SATELLITE_FOLLOWUP,
    CONF_REFINE_PROMPT,
    CONF_REFINE_SPEECH,
    CONF_TOKEN,
    CONF_URL,
    DEFAULT_ALLOW_LLM_TOOLS,
    DEFAULT_ASSIST_FILTER,
    DEFAULT_CALENDAR_LLM,
    DEFAULT_NLU_RAG,
    DEFAULT_QUIET_ACK,
    DEFAULT_SATELLITE_FOLLOWUP,
    DEFAULT_REFINE_SPEECH,
    DEFAULT_URL,
    DOMAIN,
    LANGUAGE_ALL,
    LAST_EXECUTE_SESSION,
    LAST_SESSION,
    SERVICE_TURNS,
    continue_after_reply,
    engine_headers,
    engine_url_candidates,
    is_voice_satellite,
    keeps_conversation,
    parse_session_id,
    resolve_personality,
)
from .engine import async_refresh_engine_settings, async_sync_time_zone, cached_engine_settings
from .engine_http import SchemaError, post_parse
from .lang_select import advertised_languages, default_pack, enabled_packs, resolve_pack, speak_tag
from .lookup import ground_lookup_reply, lookup_answer_context, lookup_miss
from .contracts import executable_intents
from .executor import execute_plan
from .undo_priors import stamp_then_execute
from .fallback import (
    append_llm_turn,
    calendar_query_only,
    calendar_readback,
    forget_old_llm_sessions,
    llm_conversation_id,
)
from .intents import keep_lab_plan, registered_intent_names
from .passthrough import async_delegate_default_agent
from .reminders import (
    async_delegate_reminder,
    keep_parsed_speech_for_reminders,
    should_delegate,
)
from .rag_tools import (
    leaks_klar_tools,
    parse_tool_reply,
)
from .assist_tools import stream_assist_with_ha_tools
from .chat_tools import chat_tool_prompt, chat_tool_schemas, stream_assist_with_chat_tools
from .engine_llm import EngineAssistMissing, stream_engine_assist
from .news import compose_news_briefing, prepare_news_briefing
from .policy_actions import (
    continues_after_reject,
    hit_and_payload,
    keeps_engine_chat,
    render_user_template,
    routes_general_chat,
    skips_llm_fallback,
)
from .refine import (
    async_finish_speech,
    emit_assistant_speech,
    isolated_conversation_id,
    refine_band_from_payload,
    skip_rewrite,
)
from .quiet import play_chime, quiet_ack_applies
from .sensor import remember_turn
from .speech import carry_personality_prefix, finish_clock_speech

_LOGGER = logging.getLogger(__name__)

_UNREACHABLE = {
    "de": "Klar antwortet gerade nicht.",
    "en": "Klar is not responding right now.",
    "fr": "Klar ne répond pas pour le moment.",
}

_SCHEMA = {
    "de": "Klar hat etwas Unerwartetes geantwortet.",
    "en": "Klar sent an unexpected reply.",
    "fr": "Klar a renvoyé une réponse inattendue.",
}

_DONE = {"de": "Erledigt.", "en": "Done.", "fr": "C'est fait."}
_UNKNOWN = {"de": "Das habe ich nicht verstanden.", "en": "I did not understand that.", "fr": "Je n'ai pas compris."}


def _cue(table: dict[str, str], pack: str, fallback: str) -> str:
    return table.get(pack) or fallback


def _ack_speech(engine_speech: str, pack: str, executed: bool) -> str:
    if engine_speech.strip():
        return engine_speech
    if executed:
        return _cue(_DONE, pack, "OK")
    return engine_speech


async def async_setup_entry(
    hass: HomeAssistant,
    entry: ConfigEntry,
    async_add_entities: AddEntitiesCallback,
) -> None:
    async_add_entities([KlarConversationEntity(hass, entry)])


def _speech_from_result(result: ConversationResult) -> str:
    speech = result.response.speech or {}
    plain = speech.get("plain") or {}
    return str(plain.get("speech") or "")


def _was_published(result: ConversationResult | None) -> bool:
    if result is None:
        return False
    speech = result.response.speech or {}
    plain = speech.get("plain") or {}
    extra = plain.get("extra_data")
    return bool(isinstance(extra, dict) and extra.get("klar_published"))


def _speech_result(pack: str, speech: str, published: bool, open_mic: bool) -> ConversationResult:
    response = intent.IntentResponse(language=speak_tag(pack))
    extra = {"klar_published": True} if published else None
    response.async_set_speech(speech, extra_data=extra)
    return ConversationResult(
        conversation_id=isolated_conversation_id(),
        response=response,
        continue_conversation=open_mic,
    )


class KlarConversationEntity(ConversationEntity):
    _attr_name = "Klar"
    _attr_supported_features = conversation.ConversationEntityFeature.CONTROL
    _attr_supports_streaming = True

    @property
    def suggested_object_id(self) -> str:
        """Keep `conversation.klar_nlu` stable for existing Assist pipelines while displaying `Klar`."""
        return DOMAIN

    def __init__(self, hass: HomeAssistant, entry: ConfigEntry) -> None:
        self.hass = hass
        self._entry = entry
        self._attr_unique_id = entry.entry_id
        self._attr_device_info = DeviceInfo(
            identifiers={(DOMAIN, entry.entry_id)},
            name="Klar",
            manufacturer="FABBricate IT Solutions",
        )

    def _engine_settings(self) -> dict:
        return cached_engine_settings(self.hass, self._entry)

    def _packs(self) -> list[str]:
        languages = self._engine_settings().get("languages")
        if isinstance(languages, list):
            return enabled_packs(
                languages or LANGUAGE_ALL,
                getattr(self.hass.config, "language", None),
            )
        return enabled_packs(
            self._entry.options.get(CONF_LANGUAGES),
            getattr(self.hass.config, "language", None),
        )

    def _request_pack(self, language: str | None) -> str:
        if language:
            return resolve_pack(language, self._packs())
        languages = self._engine_settings().get("languages")
        if isinstance(languages, list) and len(languages) == 1:
            return str(languages[0])
        hass_language = getattr(self.hass.config, "language", None)
        return default_pack(self._entry.options.get(CONF_LANGUAGES), hass_language)

    @property
    def supported_languages(self) -> list[str]:
        settings = self._engine_settings()
        experimental = bool(settings.get("experimental_languages"))
        selected: list[str] = []
        languages = settings.get("languages")
        if isinstance(languages, list):
            selected = [str(code) for code in languages if isinstance(code, str)]
        default = settings.get("default_language")
        if isinstance(default, str) and default.strip():
            selected.append(default.strip())
        return advertised_languages(experimental=experimental, selected=selected)

    @property
    def _url(self) -> str:
        return (
            self._entry.options.get(CONF_URL)
            or self._entry.data.get(CONF_URL)
            or DEFAULT_URL
        ).rstrip("/")

    def _assistant(self) -> str | None:
        if self._entry.options.get(CONF_ASSIST_FILTER, DEFAULT_ASSIST_FILTER):
            return "conversation"
        return None

    def _personality(self) -> str:
        settings = self._engine_settings()
        if settings.get("personality"):
            return resolve_personality(settings.get("personality"))
        return resolve_personality(self._entry.options.get(CONF_PERSONALITY))

    def _extra_prompt(self) -> str:
        settings = self._engine_settings()
        if "extra_prompt" in settings:
            return str(settings.get("extra_prompt") or "")
        return str(self._entry.options.get(CONF_REFINE_PROMPT) or "")

    def _flag(self, key: str, option_key: str, default: bool) -> bool:
        settings = self._engine_settings()
        if key in settings:
            return bool(settings.get(key))
        return bool(self._entry.options.get(option_key, default))

    def _refine_bands(self) -> list[str]:
        raw = self._engine_settings().get("refine_bands")
        if isinstance(raw, list):
            return [str(item) for item in raw if isinstance(item, str)]
        if self._flag("refine_speech", CONF_REFINE_SPEECH, DEFAULT_REFINE_SPEECH):
            return ["status"]
        return []

    def _token(self) -> str | None:
        stored = (self.hass.data.get(DOMAIN) or {}).get(self._entry.entry_id) or {}
        token = stored.get("token") or self._entry.options.get(CONF_TOKEN) or self._entry.data.get(CONF_TOKEN)
        return str(token) if token else None

    def _headers(self) -> dict[str, str]:
        token = self._token()
        return {"X-Klar-Token": token} if token else {}

    def _exposed(self, entity_id: str) -> bool:
        if not self._assistant():
            return True
        try:
            return bool(async_should_expose(self.hass, "conversation", entity_id))
        except Exception:  # noqa: BLE001 — expose store is a system boundary
            return False

    async def _async_handle_message(self, user_input: ConversationInput, chat_log: ChatLog) -> ConversationResult:
        pack = self._request_pack(user_input.language)
        try:
            return await asyncio.wait_for(self._async_handle_message_inner(user_input, chat_log), timeout=45.0)
        except TimeoutError:
            _LOGGER.warning("Klar turn timed out after 45s for %r", (user_input.text or "")[:80])
            cid = user_input.conversation_id or getattr(chat_log, "conversation_id", None)
            return await self._spoken(user_input, chat_log, pack, _cue(_UNREACHABLE, pack, "Klar took too long to answer."), cid, False, "error")

    async def _async_handle_message_inner(self, user_input: ConversationInput, chat_log: ChatLog) -> ConversationResult:
        # Bind the turn to Home Assistant's chat session (or the voice device) before
        # anything reads the id. A turn without an id must not land in a shared session.
        user_input = replace(
            user_input,
            conversation_id=self._service_session(user_input)
            or parse_session_id(
                user_input.conversation_id,
                user_input.device_id,
                getattr(user_input, "satellite_id", None),
                getattr(chat_log, "conversation_id", None),
            ),
        )
        await async_refresh_klar_hosts(self.hass)
        await async_refresh_engine_settings(self.hass, self._entry)
        await async_sync_time_zone(self.hass, self._entry)
        pack = self._request_pack(user_input.language)
        # H-24: HA sentence triggers (Music Assistant blueprint, Custom Sentences
        # wired as conversation triggers) run before Klar claims the turn.
        triggered = await self._sentence_triggers(user_input, chat_log, pack)
        if triggered is not None:
            return triggered
        payload = await self._parse(
            user_input.text, user_input.conversation_id, pack, user_input.device_id, getattr(user_input, "satellite_id", None)
        )
        # D-18: parse only proposes teach; confirm on the write-gated entities route.
        await self._confirm_teach(payload.get("teach"))
        engine_speech = str(payload.get("speech") or "")
        decision = payload.get("decision") if isinstance(payload.get("decision"), dict) else {}
        decision_type = str(decision.get("type") or "")
        intents = keep_lab_plan(executable_intents(payload), registered_intent_names(self.hass))
        if should_delegate(payload, intents):
            delegated = await async_delegate_reminder(self.hass, user_input)
            if delegated is not None:
                return delegated
        if payload.get("unreachable"):
            defaulted = await async_delegate_default_agent(self.hass, user_input)
            if defaulted is not None:
                return defaulted
        speech = _ack_speech(engine_speech, pack, decision_type == "execute" and bool(intents))
        clarify = decision_type in {"clarify", "confirm"}
        chat = decision_type in {"chat", "chat_data_external"}
        conversation_id = payload.get("conversation_id") or user_input.conversation_id
        self._remember_session(LAST_SESSION, conversation_id)

        if payload.get("briefing") and not (chat and self._news_briefing()):
            return await self._spoken(
                user_input, chat_log, pack, _ack_speech(engine_speech, pack, False), conversation_id, False
            )

        retrieval = payload.get("retrieval") if isinstance(payload.get("retrieval"), dict) else None
        hit, action = hit_and_payload(payload)
        if hit == "template" and action:
            rendered = await render_user_template(self.hass, action, user_input.text, self._exposed)
            if rendered:
                speech = rendered
        if hit == "llm" and action and not clarify and decision_type != "execute" and not payload.get("unreachable"):
            fallback, fetched = await self._fallback(
                user_input, chat_log, pack, True, retrieval=retrieval, extra_system=action,
                conversation_id=conversation_id,
            )
            replied = await self._after_fallback(
                user_input, chat_log, pack, fallback, speech, conversation_id, fetched
            )
            if replied is not None:
                return replied
        reason = str(decision.get("reason") or "")
        # H-24: any Klar rejection continues to the HA default agent (Custom
        # Sentences, reminder package), then to the LLM fallback.
        if (
            continues_after_reject(decision_type, reason)
            and not clarify
            and not intents
            and not payload.get("unreachable")
        ):
            defaulted = await async_delegate_default_agent(self.hass, user_input)
            if defaulted is not None:
                return defaulted
        if (
            routes_general_chat(decision_type, reason)
            and not skips_llm_fallback(hit)
            and (payload.get("briefing") or not keeps_engine_chat(hit, chat, engine_speech))
            and not clarify
            and not intents
            and not payload.get("unreachable")
        ):
            fallback, fetched = await self._fallback(
                user_input, chat_log, pack, chat, retrieval=retrieval, conversation_id=conversation_id,
            )
            replied = await self._after_fallback(
                user_input, chat_log, pack, fallback, speech, conversation_id, fetched
            )
            if replied is not None:
                return replied

        if decision_type == "execute" and intents:
            plan = intents
            executed = await stamp_then_execute(
                self.hass,
                user_input,
                plan,
                pack,
                self._assistant(),
                self._exposed,
                url=self._url,
                token=self._token(),
                conversation_id=conversation_id,
                execute_plan=execute_plan,
            )
            outcome = str(executed.get("outcome") or "")
            keep_reminder = outcome not in {"error", "partial"} and keep_parsed_speech_for_reminders(
                intents, engine_speech
            )
            if executed.get("speech") and not keep_reminder:
                speech = carry_personality_prefix(engine_speech, str(executed["speech"]), self._personality(), pack)
            if executed.get("outcome") == "error":
                decision_type = "error"
            else:
                self._remember_session(LAST_EXECUTE_SESSION, conversation_id)
            if (
                executed.get("outcome") != "error"
                and self._calendar_llm()
                and calendar_query_only(plan)
            ):
                extra = getattr(user_input, "extra_system_prompt", None)
                extra_s = extra if isinstance(extra, str) else None
                fallback, _fetched = await self._fallback(
                    user_input,
                    chat_log,
                    pack,
                    True,
                    user_text=calendar_readback(pack, speech),
                    kind="calendar",
                    facts=speech,
                    extra_system=extra_s,
                    conversation_id=conversation_id,
                    offer_data_tools=False,
                )
                llm = _speech_from_result(fallback) if fallback is not None else ""
                if llm.strip():
                    return await self._spoken(
                        user_input,
                        chat_log,
                        pack,
                        llm,
                        conversation_id,
                        False,
                        "llm",
                        _was_published(fallback),
                    )
            if self._quiet_ack() and quiet_ack_applies(executed, plan, payload.get("quiet_ack_eligible") if isinstance(payload.get("quiet_ack_eligible"), bool) else None):
                await play_chime(self.hass, user_input)
                return await self._spoken(
                    user_input, chat_log, pack, "", conversation_id, False, "chime"
                )
        spoken_decision = "clock" if payload.get("clock_answer") else decision_type
        return await self._spoken(
            user_input,
            chat_log,
            pack,
            speech,
            conversation_id,
            keeps_conversation(decision_type),
            spoken_decision,
            False,
            refine_band_from_payload(payload),
        )

    async def _after_fallback(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
        fallback: ConversationResult | None,
        speech: str,
        conversation_id: str | None,
        fetched: bool = False,
    ) -> ConversationResult | None:
        if fallback is None:
            return None
        tooled = await self._klar_tool_turn(user_input, chat_log, pack, fallback)
        if tooled is not None:
            return tooled
        llm = _speech_from_result(fallback)
        if leaks_klar_tools(llm):
            llm = speech.strip() or _cue(_UNKNOWN, pack, "I did not understand that.")
            return await self._spoken(user_input, chat_log, pack, llm, conversation_id, False)
        self._note_llm_turn(user_input, llm)
        decision = "chat_data_external" if fetched else "chat"
        return await self._spoken(
            user_input, chat_log, pack, llm, conversation_id,
            bool(getattr(fallback, "continue_conversation", False)), decision,
            _was_published(fallback),
        )

    async def _spoken(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
        speech: str,
        conversation_id: str | None,
        continue_conversation: bool,
        decision: str = "",
        published: bool = False,
        refine_band: str | None = None,
    ) -> ConversationResult:
        if decision == "clock":
            speech = finish_clock_speech(speech, pack)
        if not skip_rewrite(decision):
            speech, refine_posted = await async_finish_speech(
                self.hass,
                self._flag("refine_speech", CONF_REFINE_SPEECH, DEFAULT_REFINE_SPEECH),
                None,
                False,
                speech,
                user_input.context,
                pack,
                pack,
                self._personality(),
                self._extra_prompt(),
                self._allow_llm_tools(),
                conversation_id,
                chat_log,
                user_input.agent_id,
                refine_band,
                self._refine_bands(),
                cue=decision == "execute",
            )
            published = published or refine_posted
        remember_turn(
            self.hass,
            self._entry.entry_id,
            user_input.text if self._store_raw_text() else "",
            speech if self._store_raw_text() else "",
            decision,
            self._preferred_area(user_input.device_id, getattr(user_input, "satellite_id", None)),
        )
        if speech.strip() and not published:
            await emit_assistant_speech(chat_log, user_input.agent_id, speech)
        response = intent.IntentResponse(language=speak_tag(pack))
        kinds = getattr(intent, "IntentResponseType", None)
        if decision == "error":
            # H-17: a failed plan must not look like action_done.
            code = getattr(intent, "IntentResponseErrorCode", None)
            failed = getattr(code, "FAILED_TO_HANDLE", None) if code is not None else None
            if failed is not None and hasattr(response, "async_set_error"):
                response.async_set_error(failed, speech)
            else:
                response.async_set_speech(speech)
        else:
            query = getattr(kinds, "QUERY_ANSWER", None) if kinds is not None else None
            if query is not None and decision in {"chat", "chat_data_external", "llm"}:
                response.response_type = query
            response.async_set_speech(speech)
        open_mic = self._open_mic(user_input, continue_conversation, decision)
        return ConversationResult(
            conversation_id=conversation_id,
            response=response,
            continue_conversation=open_mic,
        )

    async def _sourced_answer(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
        conversation_id: str | None,
    ) -> ConversationResult:
        ctx = await lookup_answer_context(self.hass, pack, user_input.text, url=self._url, token=self._token())
        facts = [str(item) for item in (ctx or {}).get("facts") or [] if isinstance(item, str) and item.strip()]
        if not facts:
            miss = str((ctx or {}).get("miss") or "") or lookup_miss(pack)
            return await self._spoken(user_input, chat_log, pack, miss, conversation_id, False, "chat")
        # Do not stream the draft. _spoken emits the final sentence, and a second
        # stream makes the satellite say the fact twice.
        fallback, _fetched = await self._fallback(
            user_input,
            chat_log,
            pack,
            True,
            publish=False,
            extra_system=str((ctx or {}).get("instruction") or ""),
            conversation_id=conversation_id,
            offer_data_tools=False,
        )
        llm = _speech_from_result(fallback) if fallback is not None else ""
        checked = await ground_lookup_reply(
            self.hass, user_input.text, llm, facts, url=self._url, token=self._token()
        )
        spoken = checked if checked else str((ctx or {}).get("source_speech") or "") or " ".join(facts)
        self._note_llm_turn(user_input, spoken)
        return await self._spoken(user_input, chat_log, pack, spoken, conversation_id, False, "chat")

    async def _briefing(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
        intro: str,
        conversation_id: str | None,
        topic: str = "",
    ) -> ConversationResult | None:
        utterance = getattr(user_input, "text", "") or ""
        earlier = " ".join(user for user, _answer in self._llm_turns(self._llm_session_id(user_input)))
        prepared = await prepare_news_briefing(
            self.hass,
            pack,
            utterance=utterance,
            earlier=earlier,
            intro=intro,
            topic=topic,
            url=self._url,
            token=self._token(),
        )
        if prepared is not None and prepared.get("action") == "read":
            spoken = str(prepared.get("speech") or "").strip()
            if spoken:
                self._note_llm_turn(user_input, spoken)
                # One pipeline reply. A separate satellite announce of the intro ends the
                # voice run, and listening again stops the article before it finishes.
                return await self._spoken(user_input, chat_log, pack, spoken, conversation_id, False, "chat")
        clean_topic = str((prepared or {}).get("topic") or "").strip()
        extra = getattr(user_input, "extra_system_prompt", None)
        extra_s = extra if isinstance(extra, str) else None
        if clean_topic:
            note = f"Thema: {clean_topic}." if pack == "de" or pack.startswith("de-") else f"Topic: {clean_topic}."
            extra_s = f"{note}\n{extra_s}" if extra_s else note
        kind = str((prepared or {}).get("kind") or ("news" if intro else "news_follow"))
        headlines = [str(item) for item in (prepared or {}).get("headlines") or [] if isinstance(item, str) and item.strip()]
        result, _fetched = await self._fallback(
            user_input,
            chat_log,
            pack,
            True,
            publish=False,
            kind=kind,
            facts=headlines,
            extra_system=extra_s,
            conversation_id=conversation_id,
            offer_data_tools=False,
        )
        llm = _speech_from_result(result) if result is not None else ""
        composed = await compose_news_briefing(
            self.hass,
            pack,
            intro=intro,
            llm=llm,
            headlines=headlines,
            url=self._url,
            token=self._token(),
        )
        spoken = (composed or "").strip() or intro or _cue(_DONE, pack, "OK")
        self._note_llm_turn(user_input, spoken)
        return await self._spoken(user_input, chat_log, pack, spoken, conversation_id, False, "chat")

    def _nlu_rag(self) -> bool:
        return self._flag("nlu_rag", CONF_NLU_RAG, DEFAULT_NLU_RAG)

    def _web_lookup(self) -> bool:
        return bool(self._engine_settings().get("web_lookup"))

    def _news_briefing(self) -> bool:
        return bool(self._engine_settings().get("news_briefing"))

    def _store_raw_text(self) -> bool:
        return bool(self._engine_settings().get("support_bundle_raw_text"))

    def _quiet_ack(self) -> bool:
        return self._flag("quiet_ack", CONF_QUIET_ACK, DEFAULT_QUIET_ACK)

    def _open_mic(self, user_input: ConversationInput, requested: bool, decision: str) -> bool:
        return continue_after_reply(
            requested,
            decision,
            is_voice_satellite(getattr(user_input, "satellite_id", None)),
            self._satellite_followup(),
        )

    def _satellite_followup(self) -> bool:
        return self._flag("satellite_followup", CONF_SATELLITE_FOLLOWUP, DEFAULT_SATELLITE_FOLLOWUP)

    def _calendar_llm(self) -> bool:
        return self._flag("calendar_llm", CONF_CALENDAR_LLM, DEFAULT_CALENDAR_LLM)

    def _allow_llm_tools(self) -> bool:
        return self._flag("allow_llm_tools", CONF_ALLOW_LLM_TOOLS, DEFAULT_ALLOW_LLM_TOOLS)

    async def async_reload(self, language: str | None = None) -> None:
        """Honor conversation.reload; registered intents are read live."""
        del language
        registered_intent_names(self.hass)

    async def _sentence_triggers(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
    ) -> ConversationResult | None:
        handle = getattr(conversation, "async_handle_sentence_triggers", None)
        if handle is None:
            return None
        try:
            result = await asyncio.wait_for(handle(self.hass, user_input, chat_log), timeout=5.0)
        except TypeError:
            try:
                result = await asyncio.wait_for(handle(self.hass, user_input), timeout=5.0)
            except Exception:  # noqa: BLE001 — HA trigger API is a system boundary
                return None
        except Exception:  # noqa: BLE001 — HA trigger API is a system boundary
            return None
        if result is None:
            return None
        if isinstance(result, ConversationResult):
            return result
        speech = result if isinstance(result, str) else _speech_from_result(result)
        if not speech:
            return None
        return await self._spoken(user_input, chat_log, pack, speech, user_input.conversation_id, False, "trigger")

    async def _klar_tool_turn(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
        fallback: ConversationResult,
    ) -> ConversationResult | None:
        if not self._nlu_rag():
            return None
        tool = parse_tool_reply(_speech_from_result(fallback))
        if tool is None:
            return None
        if tool.get("tool") == "klar.parse" and tool.get("text"):
            payload = await self._parse(
                str(tool["text"]), user_input.conversation_id, pack, user_input.device_id, getattr(user_input, "satellite_id", None)
            )
            if str((payload.get("decision") or {}).get("type") or "") == "execute":
                intents = keep_lab_plan(executable_intents(payload), registered_intent_names(self.hass))
                if intents:
                    executed = await stamp_then_execute(
                        self.hass,
                        user_input,
                        intents,
                        pack,
                        self._assistant(),
                        self._exposed,
                        url=self._url,
                        token=self._token(),
                        conversation_id=payload.get("conversation_id") or user_input.conversation_id,
                        execute_plan=execute_plan,
                    )
                    speech = str(executed.get("speech") or payload.get("speech") or _cue(_DONE, pack, "OK"))
                    return await self._spoken(
                        user_input,
                        chat_log,
                        pack,
                        speech,
                        payload.get("conversation_id"),
                        False,
                        "execute",
                        False,
                        refine_band_from_payload(payload) or "command",
                    )
            speech = str(payload.get("speech") or "").strip() or _cue(_UNKNOWN, pack, "I did not understand that.")
            return await self._spoken(user_input, chat_log, pack, speech, payload.get("conversation_id"), False)
        # S-26: a raw KLAR_ACT line from the LLM must not run house control. Only
        # klar.parse (which goes through the engine) may produce an execute plan.
        if tool.get("tool") == "klar.act":
            return None
        return None

    async def _fallback(
        self,
        user_input: ConversationInput,
        chat_log: ChatLog,
        pack: str,
        chat: bool = False,
        retrieval: dict[str, Any] | None = None,
        publish: bool = True,
        user_text: str | None = None,
        kind: str | None = None,
        facts: str | list[str] | None = None,
        extra_system: str | None = None,
        conversation_id: str | None = None,
        offer_data_tools: bool = True,
    ) -> tuple[ConversationResult | None, bool]:
        del chat
        asked = (user_text or user_input.text).strip() or user_input.text
        extra_s = extra_system if extra_system is not None else getattr(user_input, "extra_system_prompt", None)
        extra_s = extra_s if isinstance(extra_s, str) else None
        session_id = self._llm_session_id(user_input)
        assist_kind = kind or "auto"
        assist_text = user_input.text if assist_kind == "calendar" else asked
        data_tools = (
            chat_tool_schemas(web_lookup=self._web_lookup(), news_briefing=self._news_briefing())
            if offer_data_tools and assist_kind not in {"news", "news_follow", "calendar"}
            else []
        )
        if data_tools:
            prompt = chat_tool_prompt(pack, data_tools)
            extra_s = f"{prompt}\n{extra_s}" if extra_s else prompt
        try:
            if data_tools:
                chat_assist = await stream_assist_with_chat_tools(
                    self.hass,
                    assist_text,
                    pack,
                    self._personality(),
                    tools=data_tools,
                    kind=assist_kind,
                    nlu_rag=self._nlu_rag(),
                    retrieval=retrieval,
                    history=self._llm_turns(session_id),
                    extra_system=extra_s,
                    extra_prompt=self._extra_prompt(),
                    conversation_id=conversation_id,
                    url=self._url,
                    token=self._token(),
                    chat_log=chat_log if publish else None,
                    agent_id=getattr(user_input, "agent_id", None),
                    publish=publish,
                )
                if chat_assist is not None:
                    speech, fetched, published = chat_assist
                    if speech:
                        return (
                            _speech_result(
                                pack, speech, published and chat_log is not None, self._open_mic(user_input, True, "chat_data_external" if fetched else "chat")
                            ),
                            fetched,
                        )
            allow_tools = self._allow_llm_tools() and not self._nlu_rag() and assist_kind not in {"news", "news_follow"}
            if allow_tools and publish and chat_log is not None:
                engine_assist = await stream_assist_with_ha_tools(
                    self.hass,
                    user_input,
                    chat_log,
                    assist_text,
                    pack,
                    self._personality(),
                    kind=assist_kind,
                    nlu_rag=False,
                    retrieval=retrieval,
                    facts=facts,
                    history=self._llm_turns(session_id),
                    extra_system=extra_s,
                    extra_prompt=self._extra_prompt(),
                    conversation_id=conversation_id,
                    url=self._url,
                    token=self._token(),
                    publish=publish,
                    agent_id=getattr(user_input, "agent_id", None),
                )
            else:
                engine_assist = None
            if engine_assist is None:
                engine_assist = await stream_engine_assist(
                    self.hass,
                    assist_text,
                    pack,
                    self._personality(),
                    chat_log if publish else None,
                    getattr(user_input, "agent_id", None),
                    kind=assist_kind,
                    allow_tools=allow_tools,
                    nlu_rag=self._nlu_rag(),
                    retrieval=retrieval,
                    facts=facts,
                    history=self._llm_turns(session_id),
                    extra_system=extra_s,
                    extra_prompt=self._extra_prompt(),
                    conversation_id=conversation_id,
                    url=self._url,
                    token=self._token(),
                    publish=publish,
                )
            if engine_assist is not None:
                speech, published = engine_assist
                if speech:
                    return (
                        _speech_result(
                            pack, speech, published and chat_log is not None, self._open_mic(user_input, True, "chat")
                        ),
                        False,
                    )
        except EngineAssistMissing:
            _LOGGER.debug("Klar LLM assist route missing")
        return None, False

    def _preferred_area(self, device_id: str | None, satellite_id: str | None = None) -> str | None:
        registry = device_registry.async_get(self.hass)
        for candidate in (device_id, satellite_id):
            if not candidate:
                continue
            device = registry.async_get(str(candidate))
            area = str(getattr(device, "area_id", "") or "") if device is not None else ""
            if area:
                return area
        return None

    async def _confirm_teach(self, teach: Any) -> None:
        """Persist a teach proposal via POST /api/entities (needs the write token)."""
        if not isinstance(teach, dict):
            return
        entity_id = str(teach.get("entity_id") or "").strip()
        alias = str(teach.get("alias") or "").strip()
        if entity_id.count(".") != 1 or len(alias) < 2 or len(alias) > 40:
            return
        if any(ch.isascii() and ord(ch) < 32 for ch in alias):
            return
        headers = engine_headers(self._token())
        session = async_get_clientsession(self.hass)
        last_err: Exception | None = None
        for base in engine_url_candidates(self._url):
            try:
                async with session.post(
                    f"{base}/api/entities",
                    json={"entity_id": entity_id, "aliases": [alias]},
                    headers=headers,
                    timeout=aiohttp.ClientTimeout(total=5),
                ) as resp:
                    resp.raise_for_status()
                return
            except (aiohttp.ClientError, TimeoutError, OSError) as err:
                last_err = err
        if last_err is not None:
            _LOGGER.warning("Klar teach confirm failed: %s", last_err)

    async def _parse(
        self, text: str, conversation_id: str | None, language: str | None, device_id: str | None, satellite_id: str | None = None
    ) -> dict[str, Any]:
        pack = self._request_pack(language)
        body: dict[str, Any] = {
            "text": text,
            "conversation_id": parse_session_id(conversation_id, device_id, satellite_id),
            "language": pack,
        }
        if not self._engine_settings():
            body["personality"] = self._personality()
        if area := self._preferred_area(device_id, satellite_id):
            body["preferred_area"] = area
        if self._nlu_rag():
            body["nlu_rag"] = True
        payload, last_err = await post_parse(
            async_get_clientsession(self.hass), self._url, body, self._headers()
        )
        if payload is not None:
            return payload
        if isinstance(last_err, SchemaError):
            _LOGGER.warning("Klar schema mismatch: %s", last_err)
            return {
                "schema_version": "2.0",
                "speech": _cue(_SCHEMA, pack, "Klar sent an unexpected reply."),
                "decision": {"type": "error", "code": "schema", "message": str(last_err)},
                "plan": None,
                "schema_error": True,
            }
        _LOGGER.warning("Klar nicht erreichbar: %s", last_err)
        return {
            "schema_version": "2.0",
            "speech": _cue(_UNREACHABLE, pack, "Klar is not responding right now."),
            "decision": {"type": "error", "code": "unreachable", "message": str(last_err or "")},
            "plan": None,
            "unreachable": True,
        }

    def _entry_store(self) -> dict[str, Any]:
        stored = (self.hass.data.get(DOMAIN) or {}).get(self._entry.entry_id)
        return stored if isinstance(stored, dict) else {}

    def _remember_session(self, key: str, conversation_id: str | None) -> None:
        """Let the Klar services reach the conversation that spoke or acted last."""
        if conversation_id:
            self._entry_store()[key] = conversation_id

    def _service_session(self, user_input: ConversationInput) -> str | None:
        """The conversation a Klar service call addresses, found by the call's context."""
        context = getattr(user_input, "context", None)
        return (self._entry_store().get(SERVICE_TURNS) or {}).get(getattr(context, "id", None))

    def _llm_session_id(self, user_input: ConversationInput) -> str:
        return llm_conversation_id(
            parse_session_id(
                user_input.conversation_id,
                user_input.device_id,
                getattr(user_input, "satellite_id", None),
            )
        )

    def _llm_turns(self, session_id: str) -> list[tuple[str, str]]:
        store = self.hass.data.setdefault(DOMAIN, {}).setdefault("llm_turns", {})
        return list(store.get(session_id) or [])

    def _note_llm_turn(self, user_input: ConversationInput, speech: str) -> None:
        session_id = self._llm_session_id(user_input)
        store = self.hass.data.setdefault(DOMAIN, {}).setdefault("llm_turns", {})
        store[session_id] = append_llm_turn(store.pop(session_id, None), user_input.text, speech)
        forget_old_llm_sessions(store)
