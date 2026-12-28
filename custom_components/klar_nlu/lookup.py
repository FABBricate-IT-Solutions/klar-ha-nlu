"""Thin Home Assistant client for Klar's engine factual lookup routes.

Wikipedia/Wikidata fetching, query wording, caching and grounding checks live
in the Rust engine (`src/lookup/`). This module only posts to `/api/v2/lookup`
and `/api/v2/lookup/ground`.
"""

from __future__ import annotations

import logging
from typing import Any

try:
    from aiohttp import ClientError, ClientTimeout
    from homeassistant.core import HomeAssistant
    from homeassistant.helpers.aiohttp_client import async_get_clientsession
except ImportError:  # stdlib tests load this module without Home Assistant
    ClientError = Exception  # type: ignore[misc,assignment]

    class ClientTimeout:  # type: ignore[no-redef]
        def __init__(self, total: float = 0) -> None:
            self.total = total

    HomeAssistant = Any
    async_get_clientsession = None  # type: ignore[assignment]

from .const import engine_headers, engine_url_candidates

_LOGGER = logging.getLogger(__name__)
_LOOKUP_TIMEOUT = ClientTimeout(total=12)
_GROUND_TIMEOUT = ClientTimeout(total=5)
_FALLBACK_MISS = {
    "de": "Dazu habe ich keine aktuelle Quelle.",
    "en": "I don't have a current source for that.",
    "fr": "Je n'ai pas de source à jour pour ça.",
}


def lookup_miss(pack: str) -> str:
    if pack in _FALLBACK_MISS:
        return _FALLBACK_MISS[pack]
    base = (pack or "en").split("-", 1)[0]
    return _FALLBACK_MISS.get(base, _FALLBACK_MISS["en"])


async def _post_json(
    hass: HomeAssistant,
    path: str,
    body: dict[str, Any],
    *,
    url: str,
    token: str | None = None,
    request_timeout: ClientTimeout,
    session: Any = None,
) -> dict[str, Any] | None:
    client = session or (async_get_clientsession(hass) if async_get_clientsession is not None else None)
    if client is None or not url:
        return None
    headers = engine_headers(token, extra={"Accept": "application/json"})
    for base in engine_url_candidates(url.rstrip("/")):
        try:
            async with client.post(f"{base}{path}", json=body, headers=headers, timeout=request_timeout) as resp:
                if resp.status in (403, 404):
                    return None
                resp.raise_for_status()
                payload = await resp.json()
                return payload if isinstance(payload, dict) else None
        except (ClientError, TimeoutError, OSError, ValueError) as err:
            _LOGGER.debug("Klar lookup %s failed: %s", path, err)
    return None


async def lookup_answer_context(
    hass: HomeAssistant,
    pack: str,
    text: str,
    *,
    url: str,
    token: str | None = None,
    session: Any = None,
) -> dict[str, Any] | None:
    """Fetch facts, system instruction, miss line and source speech from the engine."""
    return await _post_json(
        hass,
        "/api/v2/lookup",
        {"text": text, "language": pack},
        url=url,
        token=token,
        request_timeout=_LOOKUP_TIMEOUT,
        session=session,
    )


async def ground_lookup_reply(
    hass: HomeAssistant,
    asked: str,
    reply: str,
    facts: list[str],
    *,
    url: str,
    token: str | None = None,
    session: Any = None,
) -> str | None:
    """Check whether `reply` stays within `facts`; returns the safe spoken text."""
    payload = await _post_json(
        hass,
        "/api/v2/lookup/ground",
        {"asked": asked, "reply": reply, "facts": facts},
        url=url,
        token=token,
        request_timeout=_GROUND_TIMEOUT,
        session=session,
    )
    if payload is None:
        return None
    speech = payload.get("speech")
    return str(speech) if isinstance(speech, str) else None
