"""Thin Home Assistant client for Klar's engine news-briefing routes.

Feed selection, RSS/Atom parsing, Google News URL decoding, story picking,
article extraction and reply composition live in the Rust engine (`src/news/`).
This module only reads Home Assistant's optional `feedreader` integration and
posts to `/api/v2/news/prepare` and `/api/v2/news/compose`.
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
_PREPARE_TIMEOUT = ClientTimeout(total=20)
_COMPOSE_TIMEOUT = ClientTimeout(total=5)
_MAX_URL = 2048


def _http_url(url: str) -> str:
    text = url.strip()
    if len(text) > _MAX_URL or not text.startswith(("http://", "https://")):
        return ""
    rest = text.split("://", 1)[1]
    host = rest.split("/", 1)[0].split("?", 1)[0].split("#", 1)[0]
    if not host or "@" in host:
        return ""
    if host.startswith("["):
        return text if "]" in host else ""
    name = host.split(":", 1)[0]
    return text if name.casefold() == "localhost" or "." in name else ""


def _titles_of(blob: object) -> list[str]:
    found: list[str] = []
    if isinstance(blob, dict):
        for key in ("titles", "headlines"):
            values = blob.get(key)
            if isinstance(values, list):
                found.extend(str(item).strip() for item in values)
        for value in blob.values():
            if isinstance(value, dict) and isinstance(value.get("title"), str):
                found.append(value["title"].strip())
    elif isinstance(blob, list):
        for item in blob:
            if isinstance(item, str):
                found.append(item.strip())
            elif isinstance(item, dict) and isinstance(item.get("title"), str):
                found.append(item["title"].strip())
    return [item for item in found if item]


def feedreader_sources(hass: HomeAssistant) -> tuple[list[str], list[str]]:
    """Collect optional titles and feed URLs registered by Home Assistant's feedreader."""
    titles: list[str] = []
    urls: list[str] = []
    data = getattr(hass, "data", None)
    blob = data.get("feedreader") if isinstance(data, dict) else None
    titles.extend(_titles_of(blob))
    config = getattr(hass, "config_entries", None)
    entries = []
    if config is not None and hasattr(config, "async_entries"):
        try:
            entries = list(config.async_entries("feedreader"))
        except Exception:  # noqa: BLE001 — feedreader is optional
            entries = []
    for entry in entries:
        payload = getattr(entry, "data", None)
        if not isinstance(payload, dict):
            continue
        url = _http_url(str(payload.get("url") or payload.get("feed_url") or ""))
        if url:
            urls.append(url)
    return titles, urls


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
            _LOGGER.debug("Klar news %s failed: %s", path, err)
    return None


async def prepare_news_briefing(
    hass: HomeAssistant,
    pack: str,
    *,
    utterance: str,
    earlier: str,
    intro: str,
    topic: str,
    url: str,
    token: str | None = None,
    session: Any = None,
) -> dict[str, Any] | None:
    """Fetch headlines or resolve a read-aloud story via the engine."""
    reader_titles, reader_urls = feedreader_sources(hass)
    return await _post_json(
        hass,
        "/api/v2/news/prepare",
        {
            "language": pack,
            "utterance": utterance,
            "earlier": earlier,
            "intro": intro,
            "topic": topic,
            "reader_titles": reader_titles[:20],
            "reader_urls": reader_urls[:20],
        },
        url=url,
        token=token,
        request_timeout=_PREPARE_TIMEOUT,
        session=session,
    )


async def compose_news_briefing(
    hass: HomeAssistant,
    pack: str,
    *,
    intro: str,
    llm: str,
    headlines: list[str],
    url: str,
    token: str | None = None,
    session: Any = None,
) -> str | None:
    """Compose the final spoken news reply (intro + summary/fallback + nudge)."""
    payload = await _post_json(
        hass,
        "/api/v2/news/compose",
        {"language": pack, "intro": intro, "llm": llm, "headlines": headlines[:20]},
        url=url,
        token=token,
        request_timeout=_COMPOSE_TIMEOUT,
        session=session,
    )
    if payload is None:
        return None
    speech = payload.get("speech")
    return str(speech) if isinstance(speech, str) else None
