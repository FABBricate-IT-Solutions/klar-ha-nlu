"""Lookup and news tools the chat model may call after parse returns chat."""

from __future__ import annotations

import json
from typing import Any

from .engine_llm import iter_engine_assist_events
from .lookup import lookup_answer_context, lookup_miss
from .news import prepare_news_briefing

LOOKUP = "klar.lookup"
NEWS = "klar.news"
_MAX_ROUNDS = 4


def chat_tool_schemas(*, web_lookup: bool, news_briefing: bool) -> list[dict[str, Any]]:
    tools: list[dict[str, Any]] = []
    if web_lookup:
        tools.append(
            _tool(
                LOOKUP,
                "Fetch Wikipedia or Wikidata for a world-fact question. Call this before answering facts about people, places, sizes, or offices.",
                {"query": {"type": "string", "description": "The factual question as asked."}},
                ["query"],
            )
        )
    if news_briefing:
        tools.append(
            _tool(
                NEWS,
                "Fetch current news headlines or a named story from the configured feeds.",
                {
                    "topic": {"type": "string", "description": "Optional topic or story name."},
                    "follow_up": {"type": "boolean", "description": "True when the user asks about a story already briefed."},
                },
                [],
            )
        )
    return tools


def chat_tool_prompt(pack: str, tools: list[dict[str, Any]]) -> str:
    names = [str(tool.get("function", {}).get("name") or "") for tool in tools]
    german = pack == "de" or pack.startswith("de-")
    if german:
        lines = ["Du darfst diese Werkzeuge nutzen, bevor du antwortest:"]
        if LOOKUP in names:
            lines.append("klar.lookup für Fakten von außen. Ohne Abruf keine Weltfakten erfinden.")
        if NEWS in names:
            lines.append("klar.news für aktuelle Nachrichten und Folgen zu einer Meldung.")
        lines.append("Smalltalk und Witze ohne Werkzeug beantworten.")
        return " ".join(lines)
    lines = ["You may use these tools before answering:"]
    if LOOKUP in names:
        lines.append("klar.lookup for outside facts. Do not invent world facts without a fetch.")
    if NEWS in names:
        lines.append("klar.news for current headlines and follow-ups about a story.")
    lines.append("Answer small talk and jokes without a tool.")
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
    url: str | None = None,
    token: str | None = None,
) -> tuple[str, bool] | None:
    if not tools:
        return None
    tool_messages: list[dict[str, Any]] = []
    spoken = ""
    fetched = False
    for _ in range(_MAX_ROUNDS):
        collected: list[str] = []
        calls: list[dict[str, str]] = []
        async for event in iter_engine_assist_events(
            hass,
            text,
            language,
            personality,
            kind=kind,
            allow_tools=True,
            nlu_rag=nlu_rag,
            retrieval=retrieval,
            history=history,
            extra_system=extra_system,
            extra_prompt=extra_prompt,
            conversation_id=conversation_id,
            url=url,
            token=token,
            tools=tools,
            tool_messages=tool_messages,
        ):
            kind_name = str(event.get("type") or "")
            if kind_name == "delta":
                piece = str(event.get("text") or "")
                if piece:
                    collected.append(piece)
            elif kind_name == "tool_call":
                calls.append(
                    {
                        "id": str(event.get("id") or ""),
                        "name": str(event.get("name") or ""),
                        "arguments": str(event.get("arguments") or "{}"),
                    }
                )
        spoken = "".join(collected)
        if not calls:
            return (spoken, fetched) if spoken else None
        tool_messages.append(_assistant_tool_message(calls, spoken))
        for call in calls:
            name = call["name"]
            if name not in {LOOKUP, NEWS}:
                result = ""
            else:
                result = await run_chat_tool(hass, language, name, call["arguments"], url=url, token=token)
                fetched = True
            tool_messages.append({"role": "tool", "tool_call_id": call["id"] or name, "content": result})
        spoken = ""
    return (spoken, fetched) if spoken else None


def _tool(name: str, description: str, properties: dict[str, Any], required: list[str]) -> dict[str, Any]:
    return {
        "type": "function",
        "function": {
            "name": name,
            "description": description,
            "parameters": {"type": "object", "properties": properties, "required": required},
        },
    }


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
        "tool_calls": [
            {
                "id": call["id"] or call["name"],
                "type": "function",
                "function": {"name": call["name"], "arguments": call["arguments"] or "{}"},
            }
            for call in calls
        ],
    }
