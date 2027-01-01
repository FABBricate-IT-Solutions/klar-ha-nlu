"""Home Assistant LLM API & MCP Server registration for Klar NLU (`.../api/mcp/klar_nlu`).

Registers Klar's tools via `homeassistant.helpers.llm.async_register_api` so Home Assistant's
built-in Model Context Protocol server exposes Klar alongside Spook and Assist.
"""

from __future__ import annotations

import logging
from typing import Any

import probatio
from aiohttp import ClientTimeout
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import CALLBACK_TYPE, HomeAssistant
from homeassistant.helpers import llm
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.util.json import JsonObjectType

from .const import CONF_TOKEN, CONF_URL, DEFAULT_URL, DOMAIN, engine_headers, engine_url_candidates

_LOGGER = logging.getLogger(__name__)
_MCP_TIMEOUT = ClientTimeout(total=15)
LLM_API_ID = "klar_nlu"
LLM_API_NAME = "Klar NLU"


def _resolve_engine_target(hass: HomeAssistant) -> tuple[str, str | None]:
    bucket = hass.data.get(DOMAIN) or {}
    for val in bucket.values():
        if isinstance(val, dict) and val.get("url"):
            tok = val.get("token")
            return (str(val["url"]).rstrip("/"), str(tok) if tok else None)
    for entry in hass.config_entries.async_entries(DOMAIN):
        url = entry.options.get(CONF_URL) or entry.data.get(CONF_URL) or DEFAULT_URL
        tok = entry.options.get(CONF_TOKEN) or entry.data.get(CONF_TOKEN)
        return (str(url).rstrip("/"), str(tok) if tok else None)
    return (DEFAULT_URL.rstrip("/"), None)


async def _engine_call(
    hass: HomeAssistant,
    method: str,
    path: str,
    payload: dict[str, Any] | None = None,
) -> JsonObjectType:
    base, token = _resolve_engine_target(hass)
    headers = engine_headers(token, extra={"Accept": "application/json", "Content-Type": "application/json"})
    session = async_get_clientsession(hass)
    last_err = "unreachable"
    for host in engine_url_candidates(base):
        try:
            async with session.request(
                method,
                f"{host}{path}",
                json=payload,
                headers=headers,
                timeout=_MCP_TIMEOUT,
            ) as resp:
                if resp.status < 400:
                    data = await resp.json()
                    return data if isinstance(data, dict) else {"result": data}
                last_err = f"HTTP {resp.status}"
        except Exception as err:  # noqa: BLE001 — engine HTTP is a system boundary
            last_err = str(err)
    return {"error": f"Klar engine request failed ({last_err})"}


class _KlarParseTool(llm.Tool):
    name = "klar_parse"
    description = "Parse a natural-language smart-home command using Klar NLU's deterministic 67-language Rust engine."
    parameters = probatio.Schema(
        {
            probatio.Required("text"): str,
            probatio.Optional("language"): str,
        }
    )

    async def async_call(
        self,
        hass: HomeAssistant,
        tool_input: llm.ToolInput,
        llm_context: llm.LLMContext,
    ) -> JsonObjectType:
        args = tool_input.tool_args
        body: dict[str, Any] = {"text": str(args["text"]), "dry_run": True}
        if args.get("language"):
            body["language"] = str(args["language"])
        return await _engine_call(hass, "POST", "/api/v2/parse", body)


class _KlarStatusTool(llm.Tool):
    name = "klar_status"
    description = "Inspect Klar Voice & NLU engine health, active STT/TTS engines, hardware acceleration, and benchmark status."
    parameters = probatio.Schema({})

    async def async_call(
        self,
        hass: HomeAssistant,
        tool_input: llm.ToolInput,
        llm_context: llm.LLMContext,
    ) -> JsonObjectType:
        return await _engine_call(hass, "GET", "/api/v2/voice/status")


class _KlarVoicesTool(llm.Tool):
    name = "klar_tts_voices"
    description = "List Klar's standard TTS voices, saved/cloned/designed voice profiles, and per-model TTS capabilities."
    parameters = probatio.Schema({})

    async def async_call(
        self,
        hass: HomeAssistant,
        tool_input: llm.ToolInput,
        llm_context: llm.LLMContext,
    ) -> JsonObjectType:
        return await _engine_call(hass, "GET", "/api/v2/voice/tts/voices")


class _KlarTeachSttTool(llm.Tool):
    name = "klar_teach_stt_rule"
    description = "Teach Klar's automatic STT Trainer a persistent mishearing repair rule (heard -> target) and Tier-1 ASR boost term."
    parameters = probatio.Schema(
        {
            probatio.Required("heard"): str,
            probatio.Required("target"): str,
            probatio.Optional("language"): str,
        }
    )

    async def async_call(
        self,
        hass: HomeAssistant,
        tool_input: llm.ToolInput,
        llm_context: llm.LLMContext,
    ) -> JsonObjectType:
        args = tool_input.tool_args
        body: dict[str, Any] = {"heard": str(args["heard"]), "target": str(args["target"])}
        if args.get("language"):
            body["language"] = str(args["language"])
        return await _engine_call(hass, "POST", "/api/v2/voice/stt-trainer/rules", body)


class _KlarRecentTurnsTool(llm.Tool):
    name = "klar_recent_conversations"
    description = "Inspect recent Klar NLU conversation journal turns, decisions, recognized speakers, and stage latencies."
    parameters = probatio.Schema({probatio.Optional("limit", default=20): probatio.All(probatio.Coerce(int), probatio.Range(min=1, max=100))})

    async def async_call(
        self,
        hass: HomeAssistant,
        tool_input: llm.ToolInput,
        llm_context: llm.LLMContext,
    ) -> JsonObjectType:
        limit = int(tool_input.tool_args.get("limit", 20))
        data = await _engine_call(hass, "GET", "/api/v2/conversations")
        turns = data.get("turns")
        if isinstance(turns, list):
            return {"turns": turns[:limit], "total": len(turns)}
        return data


class KlarNluAPI(llm.API):
    """Home Assistant LLM / MCP API exposing Klar NLU & Voice tools."""

    async def async_get_api_instance(self, llm_context: llm.LLMContext) -> llm.APIInstance:
        return llm.APIInstance(
            api=self,
            api_prompt=(
                "Klar NLU provides deterministic 67-language smart-home command parsing, "
                "local STT/TTS voice status, saved TTS voices, STT repair training, and recent conversation diagnostics."
            ),
            llm_context=llm_context,
            tools=[
                _KlarParseTool(),
                _KlarStatusTool(),
                _KlarVoicesTool(),
                _KlarTeachSttTool(),
                _KlarRecentTurnsTool(),
            ],
        )


def async_register_klar_mcp_api(hass: HomeAssistant, entry: ConfigEntry) -> None:
    """Register Klar NLU under Home Assistant's LLM/MCP API registry (`.../api/mcp/klar_nlu`)."""
    existing = hass.data.get(DOMAIN, {}).get("_mcp_unreg")
    if existing is not None:
        return
    try:
        unreg: CALLBACK_TYPE = llm.async_register_api(
            hass,
            KlarNluAPI(hass=hass, id=LLM_API_ID, name=LLM_API_NAME),
        )
    except Exception as err:  # noqa: BLE001 — optional HA MCP API boundary
        _LOGGER.debug("Klar MCP API registration skipped: %s", err)
        return
    hass.data.setdefault(DOMAIN, {})["_mcp_unreg"] = unreg

    def _cleanup() -> None:
        cb = hass.data.get(DOMAIN, {}).pop("_mcp_unreg", None)
        if callable(cb):
            cb()

    entry.async_on_unload(_cleanup)
