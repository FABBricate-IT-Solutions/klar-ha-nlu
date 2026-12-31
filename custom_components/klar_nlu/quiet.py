"""Quiet replies: skip TTS on simple on/off and play a short chime.

Issue #683: ``play_chime`` runs inside an active Assist satellite pipeline, so
``assist_satellite.announce`` must never run inline or with ``blocking=True``
(which deadlocks ``async_internal_announce`` against the active pipeline).
"""

from __future__ import annotations

import asyncio
import contextlib
import logging
import math
import struct
from typing import Any

try:
    from .const import DOMAIN
except ImportError:  # stdlib tests load this module without a package
    DOMAIN = "klar_nlu"

_LOGGER = logging.getLogger(__name__)
EVENT_ACK = f"{DOMAIN}_ack"
CHIME_PATH = f"/api/{DOMAIN}/chime.wav"
_CHIME_WAV: bytes | None = None
_ACTIVE_SATELLITE_STATES = frozenset({"listening", "processing", "responding"})
_PIPELINE_EXIT_INITIAL_DELAY_S = 0.1
_PIPELINE_EXIT_POLL_S = 0.05
_PIPELINE_EXIT_MAX_WAIT_S = 2.0
_PENDING_TASKS: set[asyncio.Task[Any]] = set()


def quiet_ack_applies(executed: dict[str, Any] | None, intents: list[dict[str, Any]] | None, eligible: bool | None = None) -> bool:
    del intents
    if not executed or executed.get("outcome") != "success":
        return False
    steps = executed.get("steps") or []
    return len(steps) == 1 and steps[0].get("status") == "success" and eligible is True


def chime_wav() -> bytes:
    global _CHIME_WAV
    if _CHIME_WAV is None:
        _CHIME_WAV = _render_chime()
    return _CHIME_WAV


def _render_chime() -> bytes:
    rate, count = 16000, int(16000 * 0.14)
    half = count // 2
    samples = bytearray()
    for index in range(count):
        freq = 880.0 if index < half else 1175.0
        ramp = min(1.0, index / 180.0, (count - index) / 360.0)
        value = int(14000 * ramp * math.sin(2.0 * math.pi * freq * index / rate))
        samples.extend(struct.pack("<h", max(-32767, min(32767, value))))
    data = bytes(samples)
    header = struct.pack("<4sI4s4sIHHIIHH4sI", b"RIFF", 36 + len(data), b"WAVE", b"fmt ", 16, 1, 1, rate, rate * 2, 2, 16, b"data", len(data))
    return header + data


async def async_setup_chime(hass: Any) -> None:
    stored = hass.data.setdefault(DOMAIN, {})
    if stored.get("chime_view"):
        return
    try:
        from homeassistant.components.http import HomeAssistantView
    except ImportError:
        return

    class KlarChimeView(HomeAssistantView):
        url = CHIME_PATH
        name = f"api:{DOMAIN}:chime"
        requires_auth = False

        async def get(self, request: Any) -> Any:
            from aiohttp import web

            return web.Response(body=chime_wav(), content_type="audio/wav")

    hass.http.register_view(KlarChimeView())
    stored["chime_view"] = True


async def play_chime(hass: Any, user_input: Any) -> None:
    """Schedule a non-blocking ack chime without waiting on the active satellite pipeline."""
    satellite_id = str(getattr(user_input, "satellite_id", None) or "")
    device_id = str(getattr(user_input, "device_id", None) or "")
    if await _esphome_ack(hass, satellite_id):
        return
    media_id = _chime_url(hass)
    satellites = ([satellite_id] if satellite_id and "." in satellite_id else []) + [
        eid for eid in _sibling_entities(hass, satellite_id, device_id, "assist_satellite") if eid != satellite_id
    ]
    media_players = _sibling_entities(hass, satellite_id, device_id, "media_player")
    if not satellites and not media_players:
        _fire_ack_event(hass, satellite_id, device_id)
        return
    _schedule_background(hass, _deliver_chime_after_pipeline(hass, satellite_id, device_id, satellites, media_players, media_id))


def _schedule_background(hass: Any, coro: Any) -> asyncio.Task[Any] | None:
    creator = getattr(hass, "async_create_background_task", None)
    alt = getattr(hass, "async_create_task", None)
    task = creator(coro, "klar_nlu_quiet_chime") if callable(creator) else (alt(coro) if callable(alt) else asyncio.create_task(coro))
    if isinstance(task, asyncio.Task):
        _PENDING_TASKS.add(task)
        task.add_done_callback(_PENDING_TASKS.discard)
    return task


async def _deliver_chime_after_pipeline(
    hass: Any, satellite_id: str, device_id: str, satellites: list[str], media_players: list[str], media_id: str
) -> None:
    try:
        await asyncio.sleep(_PIPELINE_EXIT_INITIAL_DELAY_S)
        await _wait_until_satellites_idle(hass, satellites)
        announce_data = {"preannounce": not media_id, **({"media_id": media_id} if media_id else {})}
        for entity_id in satellites:
            if _satellite_is_idle(hass, entity_id) and await _call(hass, "assist_satellite", "announce", announce_data, entity_id):
                return
        media_data = {"media_content_id": media_id, "media_content_type": "music", "announce": True}
        for entity_id in media_players:
            if media_id and await _call(hass, "media_player", "play_media", media_data, entity_id):
                return
        _fire_ack_event(hass, satellite_id, device_id)
    except asyncio.CancelledError:
        raise
    except Exception as err:  # noqa: BLE001 — background audio delivery is optional
        _LOGGER.debug("Quiet ack background delivery failed: %s", err)


async def _wait_until_satellites_idle(hass: Any, satellites: list[str]) -> None:
    if not satellites or all(_satellite_is_idle(hass, eid) for eid in satellites):
        return
    listen = getattr(getattr(hass, "bus", None), "async_listen", None)
    if callable(listen):
        idle, wanted = asyncio.Event(), set(satellites)

        def _on_state(ev: Any) -> None:
            if (getattr(ev, "data", None) or {}).get("entity_id") in wanted and all(_satellite_is_idle(hass, eid) for eid in satellites):
                idle.set()

        unsub = listen("state_changed", _on_state)
        try:
            if not all(_satellite_is_idle(hass, eid) for eid in satellites):
                with contextlib.suppress(TimeoutError):
                    await asyncio.wait_for(idle.wait(), timeout=_PIPELINE_EXIT_MAX_WAIT_S)
        finally:
            if callable(unsub):
                unsub()
        return
    for _ in range(max(1, int(_PIPELINE_EXIT_MAX_WAIT_S / _PIPELINE_EXIT_POLL_S))):
        if all(_satellite_is_idle(hass, eid) for eid in satellites):
            return
        await asyncio.sleep(_PIPELINE_EXIT_POLL_S)


def _satellite_is_idle(hass: Any, entity_id: str) -> bool:
    getter = getattr(getattr(hass, "states", None), "get", None)
    state = getter(entity_id) if callable(getter) else None
    return state is None or str(getattr(state, "state", "") or "").strip().lower() not in _ACTIVE_SATELLITE_STATES


def _fire_ack_event(hass: Any, satellite_id: str, device_id: str) -> None:
    fire = getattr(getattr(hass, "bus", None), "async_fire", None)
    if callable(fire):
        fire(EVENT_ACK, {"satellite_id": satellite_id, "device_id": device_id})


def _chime_url(hass: Any) -> str:
    try:
        from homeassistant.helpers.network import get_url

        return f"{get_url(hass, prefer_external=False)}{CHIME_PATH}"
    except Exception:  # noqa: BLE001 — URL helper is a system boundary
        base = str(getattr(getattr(hass, "config", None), "internal_url", None) or "").rstrip("/")
        return f"{base}{CHIME_PATH}" if base else CHIME_PATH


async def _esphome_ack(hass: Any, satellite_id: str) -> bool:
    slug = satellite_id.split(".", 1)[-1] if "." in satellite_id else satellite_id
    return bool(slug) and await _call(hass, "esphome", f"{slug}_play_ack", {}, None)


async def _call(hass: Any, domain: str, service: str, data: dict[str, Any], entity_id: str | None) -> bool:
    try:
        has_service = getattr(hass.services, "has_service", None)
        if callable(has_service) and not has_service(domain, service):
            return False
        kwargs: dict[str, Any] = {"blocking": False}
        if entity_id:
            kwargs["target"] = {"entity_id": entity_id}
        await hass.services.async_call(domain, service, data, **kwargs)
        return True
    except Exception as err:  # noqa: BLE001 — satellite audio is optional
        _LOGGER.debug("Quiet ack via %s.%s failed: %s", domain, service, err)
        return False


def _sibling_entities(hass: Any, satellite_id: str, device_id: str, domain: str) -> list[str]:
    found: list[str] = []
    try:
        from homeassistant.helpers import entity_registry

        registry = entity_registry.async_get(hass)
        wanted = {item for item in (device_id,) if item}
        entity = registry.async_get(satellite_id) if satellite_id else None
        ent_dev = getattr(entity, "device_id", None) if entity else None
        if isinstance(ent_dev, str) and ent_dev:
            wanted.add(ent_dev)
        if not wanted:
            return found
        for entry in registry.entities.values():
            eid = getattr(entry, "entity_id", "")
            if getattr(entry, "device_id", None) in wanted and isinstance(eid, str) and eid.startswith(f"{domain}.") and eid not in found:
                found.append(eid)
    except Exception:  # noqa: BLE001 — HA registry unavailable in unit tests
        return found
    return found
