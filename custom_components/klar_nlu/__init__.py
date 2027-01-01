from __future__ import annotations

import logging

from homeassistant.config_entries import ConfigEntry
from homeassistant.const import EVENT_HOMEASSISTANT_STOP, Platform
from homeassistant.core import HomeAssistant
from homeassistant.exceptions import ConfigEntryNotReady

from .addon_host import async_refresh_klar_hosts
from .const import (
    CONF_ALLOW_LLM_TOOLS,
    CONF_ASSIST_FILTER,
    CONF_CALENDAR_LLM,
    CONF_CHANNEL,
    CONF_LANGUAGES,
    CONF_MODE,
    CONF_NLU_RAG,
    CONF_PERSONALITY,
    CONF_QUIET_ACK,
    CONF_REFINE_PROMPT,
    CONF_REFINE_SPEECH,
    CONF_TOKEN,
    CONF_URL,
    DEFAULT_ALLOW_LLM_TOOLS,
    DEFAULT_CALENDAR_LLM,
    DEFAULT_NLU_RAG,
    DEFAULT_QUIET_ACK,
    DEFAULT_REFINE_SPEECH,
    DEFAULT_URL,
    DOMAIN,
    MODE_LOCAL,
    resolve_channel,
    resolve_personality,
)
from .engine import (
    KlarEngine,
    async_check_engine_version,
    async_push_fallback_flag,
    async_seed_product_settings,
    async_sync_default_language,
    async_sync_time_zone,
    async_sync_unit_system,
)
from .llm_api import async_register_klar_mcp_api
from .setup_token import async_claim_setup_token
from .lang_select import engine_language_state
from .panel import async_setup_panel, async_unload_panel
from .quiet import async_setup_chime
from .services import async_setup_services, async_unload_services
from .sync import HomeGraphSync, engine_url
from .ui_proxy import async_setup_ui_proxy

PLATFORMS = [
    Platform.AI_TASK,
    Platform.CONVERSATION,
    Platform.SELECT,
    Platform.SENSOR,
    Platform.SWITCH,
    Platform.TTS,
]
_LOGGER = logging.getLogger(__name__)


async def async_setup_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    hass.data.setdefault(DOMAIN, {})
    engine: KlarEngine | None = None
    if entry.options.get(CONF_MODE, entry.data.get(CONF_MODE)) == MODE_LOCAL:
        engine = KlarEngine(
            hass,
            channel=resolve_channel(
                entry.options.get(CONF_CHANNEL, entry.data.get(CONF_CHANNEL))
            ),
        )
        try:
            await engine.async_start()
        except Exception as err:
            raise ConfigEntryNotReady(str(err)) from err
        async def _stop_on_shutdown(_event) -> None:
            await engine.async_stop()

        entry.async_on_unload(
            hass.bus.async_listen_once(EVENT_HOMEASSISTANT_STOP, _stop_on_shutdown)
        )
    token = (engine.token if engine is not None else None) or entry.options.get(
        CONF_TOKEN
    ) or entry.data.get(CONF_TOKEN)
    url = engine_url(entry)
    # 6.6: claim the App auto-token when the entry still has none (upgrade / empty form).
    if not token and engine is None:
        claimed = await async_claim_setup_token(hass, url)
        if claimed:
            token = claimed
            hass.config_entries.async_update_entry(
                entry,
                data={**dict(entry.data), CONF_TOKEN: claimed},
            )
    sync = HomeGraphSync(hass, entry, url, token)
    hass.data[DOMAIN][entry.entry_id] = {
        "engine": engine,
        "token": token,
        "sync": sync,
        "url": url,
        "applied_options": dict(entry.options),
        "engine_settings": {},
    }
    await async_refresh_klar_hosts(hass)
    await async_check_engine_version(hass, url, token)
    await hass.config_entries.async_forward_entry_setups(entry, PLATFORMS)
    await sync.async_start()
    await async_setup_services(hass)
    await async_setup_chime(hass)
    async_register_klar_mcp_api(hass, entry)
    try:
        await async_setup_ui_proxy(hass)
        await async_setup_panel(hass)
    except Exception:
        _LOGGER.exception("Klar sidebar panel failed; engine still loads")
    await _async_load_engine_settings(hass, entry)
    entry.async_on_unload(entry.add_update_listener(_async_on_update))
    return True


def _option(entry: ConfigEntry, key: str) -> object:
    return entry.options.get(key, entry.data.get(key))


def _pipeline_flags(entry: ConfigEntry) -> dict[str, object]:
    return {
        "nlu_rag": bool(entry.options.get(CONF_NLU_RAG, DEFAULT_NLU_RAG)),
        "refine_speech": bool(entry.options.get(CONF_REFINE_SPEECH, DEFAULT_REFINE_SPEECH)),
        "calendar_llm": bool(entry.options.get(CONF_CALENDAR_LLM, DEFAULT_CALENDAR_LLM)),
        "quiet_ack": bool(entry.options.get(CONF_QUIET_ACK, DEFAULT_QUIET_ACK)),
        "allow_llm_tools": bool(
            entry.options.get(CONF_ALLOW_LLM_TOOLS, DEFAULT_ALLOW_LLM_TOOLS)
        ),
        "fallback_llm": False,
        "extra_prompt": str(entry.options.get(CONF_REFINE_PROMPT) or ""),
    }


async def _async_load_engine_settings(hass: HomeAssistant, entry: ConfigEntry) -> None:
    stored = (hass.data.get(DOMAIN) or {}).get(entry.entry_id) or {}
    token = stored.get("token") or _option(entry, CONF_TOKEN)
    url = stored.get("url") or _option(entry, CONF_URL) or DEFAULT_URL
    languages, _chrome = engine_language_state(
        entry.options.get(CONF_LANGUAGES),
        getattr(hass.config, "language", None),
    )
    await async_seed_product_settings(
        hass,
        entry,
        str(url),
        resolve_personality(entry.options.get(CONF_PERSONALITY)),
        token=str(token) if token else None,
        languages=languages,
        pipeline=_pipeline_flags(entry),
    )
    await async_sync_time_zone(hass, entry)
    await async_sync_default_language(hass, entry)
    await async_sync_unit_system(hass, entry)


async def _async_on_update(hass: HomeAssistant, entry: ConfigEntry) -> None:
    stored = (hass.data.get(DOMAIN) or {}).get(entry.entry_id)
    previous = dict(stored.get("applied_options") or {}) if stored else {}
    current = dict(entry.options)
    if stored is not None:
        stored["applied_options"] = current
    await async_push_fallback_flag(hass, entry, False)
    await _async_load_engine_settings(hass, entry)
    reload_keys = (
        CONF_URL,
        CONF_TOKEN,
        CONF_ASSIST_FILTER,
        CONF_CHANNEL,
        CONF_MODE,
    )
    if any(previous.get(key) != current.get(key) for key in reload_keys):
        await hass.config_entries.async_reload(entry.entry_id)


async def async_unload_entry(hass: HomeAssistant, entry: ConfigEntry) -> bool:
    unload_ok = await hass.config_entries.async_unload_platforms(entry, PLATFORMS)
    stored = hass.data[DOMAIN].pop(entry.entry_id, None) or {}
    sync = stored.get("sync")
    if sync is not None:
        await sync.async_stop()
    engine = stored.get("engine")
    if engine is not None:
        await engine.async_stop()
    # H-21: drop per-conversation LLM history with the entry.
    (hass.data.get(DOMAIN) or {}).pop("llm_turns", None)
    await async_unload_services(hass)
    await async_unload_panel(hass)
    return unload_ok
