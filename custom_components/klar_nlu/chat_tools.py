"""Lookup and news tools the chat model may call after parse returns chat."""

from __future__ import annotations

import json
from typing import Any

from .engine_llm import _tool_speech, iter_engine_assist_events
from .lookup import lookup_answer_context, lookup_miss
from .news import prepare_news_briefing
from .stream import emit_delta_stream, iter_token_deltas

LOOKUP = "klar.lookup"
NEWS = "klar.news"
_MAX_ROUNDS = 4


def chat_tool_schemas(*, web_lookup: bool, news_briefing: bool) -> list[dict[str, Any]]:
    tools: list[dict[str, Any]] = []
    if web_lookup:
        tools.append(_tool(
            LOOKUP,
            "Fetch Wikipedia or Wikidata for a world-fact question. Always call this before answering facts about people, places, sizes, or offices.",
            {"query": {"type": "string", "description": "The factual question as asked."}},
            ["query"],
        ))
    if news_briefing:
        tools.append(_tool(
            NEWS,
            "Fetch current news headlines or a named story from the configured feeds. Always call this when asked for news, headlines, or what is new.",
            {"topic": {"type": "string", "description": "Optional topic or story name."}, "follow_up": {"type": "boolean", "description": "True when the user asks about a story already briefed."}},
            [],
        ))
    return tools


def chat_tool_prompt(pack: str, tools: list[dict[str, Any]]) -> str:
    names = [str(tool.get("function", {}).get("name") or "") for tool in tools]
    if pack == "de" or pack.startswith("de-"):
        lines = ["Du MUSST vor der Antwort das passende Werkzeug aufrufen:"]
        if LOOKUP in names:
            lines.append("Rufe klar.lookup auf bei Wissensfragen zu Personen, Ämtern, Orten, Zahlen oder Weltfakten — erfinde keine Fakten ohne Abruf.")
        if NEWS in names:
            lines.append("Rufe klar.news auf bei Fragen nach Nachrichten, Schlagzeilen, Aktuellem oder was es Neues gibt (mit oder ohne Thema).")
        lines.append("Antworte bei solchen Fragen niemals ohne Werkzeugaufruf und stelle keine Rückfrage stattdessen. Nenne nach dem Werkzeugaufruf die abgerufenen Fakten oder Schlagzeilen konkret in kurzen gesprochenen Sätzen ohne Markdown-Listen. Nur Smalltalk und Witze beantwortest du direkt ohne Werkzeug.")
        return " ".join(lines)
    lines = ["You MUST call the matching tool before answering:"]
    if LOOKUP in names:
        lines.append("Call klar.lookup for factual questions about people, offices, places, numbers, or world facts — never answer world facts from memory without fetching.")
    if NEWS in names:
        lines.append("Call klar.news when asked for news, headlines, current events, or what is new (with or without a topic).")
    lines.append("Never answer such questions without calling the tool first and never ask a clarifying question instead. After a tool returns, state the fetched facts or headlines directly in short plain spoken sentences without markdown lists. Answer only small talk and jokes directly without a tool.")
    return " ".join(lines)


async def run_chat_tool(
    hass: Any,
    pack: str,
    name: str,
    arguments: str,
    *,
    url: str | None = None,
    token: str | None = None,
) -> str:
    args = _args(arguments)
    if name == LOOKUP:
        query = str(args.get("query") or "").strip()
        if not query or not url:
            return lookup_miss(pack)
        ctx = await lookup_answer_context(hass, pack, query, url=url, token=token)
        facts = [str(item) for item in (ctx or {}).get("facts") or [] if isinstance(item, str) and item.strip()]
        if facts:
            return "\n".join(facts)
        return str((ctx or {}).get("miss") or "") or lookup_miss(pack)
    if name == NEWS:
        if not url:
            return lookup_miss(pack)
        topic = str(args.get("topic") or "").strip()
        prepared = await prepare_news_briefing(
            hass,
            pack,
            utterance=topic or "news",
            earlier="",
            intro="",
            topic=topic,
            url=url,
            token=token,
        )
        if prepared is not None and prepared.get("action") == "read":
            spoken = str(prepared.get("speech") or "").strip()
            if spoken:
                return spoken
        headlines = [str(item) for item in (prepared or {}).get("headlines") or [] if isinstance(item, str) and item.strip()]
        return "\n".join(headlines) if headlines else lookup_miss(pack)
    return ""


_BLOCKED = ("KLAR_PARSE:", "KLAR_ACT:", "RUFE KLAR", "CALL KLAR", "KLAR.LOOKUP", "KLAR.NEWS", "DU MUSST VOR DER ANTWORT", "YOU MUST CALL THE MATCHING TOOL")
_ECHO = ("klar.lookup", "klar.news", "rufe klar", "call klar", "werkzeug aufrufen", "erfinde keine fakten", "never answer world facts", "du musst vor der antwort", "you must call the matching tool")
_NEWS_HINTS = ("nachricht", "schlagzeil", "neues", "aktuell", "news", "headline", "briefing")


def _tool_prefix_hold(text: str) -> bool | None:
    lead = text.lstrip().upper()
    if not lead:
        return False
    for marker in _BLOCKED:
        if lead.startswith(marker):
            return None
        if marker.startswith(lead):
            return False
    return True


def _prompt_echo_tool(text: str, spoken: str, tools: list[dict[str, Any]]) -> tuple[str, dict[str, Any]] | None:
    low = (spoken or "").lower().replace("`", "")
    if not any(m in low for m in _ECHO):
        return None
    names = {str(t.get("function", {}).get("name") or "") for t in tools}
    wants_news = NEWS in names and ("klar.news" in low or ("klar.lookup" not in low and any(h in (text or "").lower() for h in _NEWS_HINTS)))
    if wants_news:
        return (NEWS, {"topic": ""})
    return (LOOKUP, {"query": text}) if LOOKUP in names else ((NEWS, {"topic": ""}) if NEWS in names else None)


async def stream_assist_with_chat_tools(
    hass: Any,
    text: str,
    language: str,
    personality: str,
    *,
    tools: list[dict[str, Any]],
    kind: str = "auto",
    nlu_rag: bool = False,
    retrieval: dict[str, Any] | None = None,
    history: list[tuple[str, str]] | None = None,
    extra_system: str | None = None,
    extra_prompt: str = "",
    conversation_id: str | None = None,
    speaker_id: str | None = None,
    url: str | None = None,
    token: str | None = None,
    chat_log: Any = None,
    agent_id: str | None = None,
    publish: bool = True,
) -> tuple[str, bool, bool] | None:
    if not tools:
        return None
    tool_messages: list[dict[str, Any]] = []
    spoken, fetched, target_log = "", False, (chat_log if publish else None)
    last_tool_result = ""
    for _ in range(_MAX_ROUNDS):
        collected: list[str] = []
        calls: list[dict[str, str]] = []
        tool_line = ""

        async def tokens(round_calls: list[dict[str, str]]):
            nonlocal tool_line
            async for event in iter_engine_assist_events(
                hass, text, language, personality, kind=kind, allow_tools=True, nlu_rag=nlu_rag,
                retrieval=retrieval, history=history, extra_system=extra_system, extra_prompt=extra_prompt,
                conversation_id=conversation_id, speaker_id=speaker_id, url=url, token=token, tools=tools, tool_messages=tool_messages,
            ):
                kind_name = str(event.get("type") or "")
                if kind_name == "delta":
                    if piece := str(event.get("text") or ""):
                        yield piece
                elif kind_name == "tool":
                    tool_line = _tool_speech(event)
                elif kind_name == "tool_call":
                    round_calls.append({"id": str(event.get("id") or ""), "name": str(event.get("name") or ""), "arguments": str(event.get("arguments") or "{}")})

        posted = await emit_delta_stream(target_log, agent_id, iter_token_deltas(tokens(calls), collected, _tool_prefix_hold))
        if tool_line:
            return (tool_line, fetched, False)
        spoken = "".join(collected)
        if not calls:
            echo = _prompt_echo_tool(text, spoken, tools)
            if echo is not None:
                if not fetched:
                    echo_name, echo_args = echo
                    arg_json = json.dumps(echo_args, ensure_ascii=False)
                    synth_calls = [{"id": f"auto_{echo_name}", "name": echo_name, "arguments": arg_json}]
                    result = await run_chat_tool(hass, language, echo_name, arg_json, url=url, token=token)
                    fetched = True
                    last_tool_result = result
                    tool_messages.append(_assistant_tool_message(synth_calls, ""))
                    tool_messages.append({"role": "tool", "tool_call_id": synth_calls[0]["id"], "content": result})
                    spoken = ""
                    continue
                if last_tool_result.strip():
                    first_line = last_tool_result.strip().splitlines()[0].strip()
                    return (first_line, True, False)
                return None
            if not spoken:
                return None
            pub = bool(posted) and target_log is not None and _tool_prefix_hold(spoken) is True
            return (spoken, fetched, pub)
        tool_messages.append(_assistant_tool_message(calls, spoken))
        for call in calls:
            name = call["name"]
            result = await run_chat_tool(hass, language, name, call["arguments"], url=url, token=token) if name in {LOOKUP, NEWS} else ""
            if result:
                last_tool_result = result
            fetched = fetched or name in {LOOKUP, NEWS}
            tool_messages.append({"role": "tool", "tool_call_id": call["id"] or name, "content": result})
        spoken = ""
    if spoken and _prompt_echo_tool(text, spoken, tools) is None:
        return (spoken, fetched, False)
    if last_tool_result.strip():
        return (last_tool_result.strip().splitlines()[0].strip(), fetched, False)
    return None


def _tool(name: str, description: str, properties: dict[str, Any], required: list[str]) -> dict[str, Any]:
    return {"type": "function", "function": {"name": name, "description": description, "parameters": {"type": "object", "properties": properties, "required": required}}}


def _args(raw: str) -> dict[str, Any]:
    try:
        parsed = json.loads(raw) if raw else {}
    except json.JSONDecodeError:
        return {}
    return parsed if isinstance(parsed, dict) else {}


def _assistant_tool_message(calls: list[dict[str, str]], spoken: str) -> dict[str, Any]:
    return {
        "role": "assistant",
        "content": spoken,
        "tool_calls": [{"id": c["id"] or c["name"], "type": "function", "function": {"name": c["name"], "arguments": c["arguments"] or "{}"}} for c in calls],
    }
