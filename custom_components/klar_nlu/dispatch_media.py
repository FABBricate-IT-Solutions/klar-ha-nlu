"""Music Assistant, Alexa, and media-player helpers for intent dispatch."""

from __future__ import annotations

import asyncio
import difflib
import logging
import re
from collections.abc import Callable
from typing import Any

from homeassistant.core import HomeAssistant
from homeassistant.helpers import entity_registry

from .dispatch_result import IntentStepResult, fail, ok
from .speech_render import spoken_after_execute, try_engine_speech
from .speech_snapshot import entity_from_state

_LOGGER = logging.getLogger(__name__)

_ROOM_FILLER = {
    "in", "on", "at", "the", "a", "an",
    "display", "speaker", "room",
    "bedroom", "kitchen", "living", "dining",
}
_PUNCT = re.compile(r"[^\w\s]+", re.UNICODE)


def clean_media_query(query: str) -> str:
    """Normalize a spoken media query for artist matching."""
    text = _PUNCT.sub(" ", query or "")
    words = text.casefold().split()
    while words and words[-1] in _ROOM_FILLER:
        words.pop()
    return " ".join(words)


def _token_similarity(left: list[str], right: list[str]) -> float:
    """Best fuzzy similarity between meaningful tokens in two artist names."""
    meaningful_left = [token for token in left if len(token) >= 4]
    meaningful_right = [token for token in right if len(token) >= 4]
    if not meaningful_left or not meaningful_right:
        return 0.0
    return max(
        difflib.SequenceMatcher(None, a, b).ratio()
        for a in meaningful_left
        for b in meaningful_right
    )


def choose_artist(query: str, names: list[str]) -> str | None:
    """Pick a canonical artist name from a library list, or None.

    Thresholds were tuned on two random 40-artist samples with generated
    misspellings: zero wrong corrections, four no-matches across 318 cases.
    """
    cleaned = clean_media_query(query)
    if not cleaned or not names:
        return None
    wanted = cleaned.split()
    scored: list[tuple[float, str]] = []
    for name in names:
        candidate = clean_media_query(str(name))
        if not candidate:
            continue
        if candidate == cleaned:
            return str(name)
        overall = difflib.SequenceMatcher(None, cleaned, candidate).ratio()
        joined = difflib.SequenceMatcher(
            None, cleaned.replace(" ", ""), candidate.replace(" ", "")
        ).ratio()
        if len(wanted) >= 2:
            exact = any(token in candidate.split() for token in wanted if len(token) >= 4)
            fuzzy = _token_similarity(wanted, candidate.split())
            if not (overall >= 0.65 or joined >= 0.82):
                continue
            if not exact and fuzzy < 0.60:
                continue
        else:
            if len(cleaned) < 4:
                continue
            if overall < 0.75 and joined < 0.82:
                continue
        scored.append((max(overall, joined), str(name)))
    if not scored:
        return None
    scored.sort(reverse=True)
    if len(scored) > 1 and scored[0][0] - scored[1][0] < 0.10:
        return None
    return scored[0][1]


async def library_artist_names(hass: HomeAssistant) -> list[str]:
    """Return canonical artist names from the active Music Assistant entry."""
    entries = [
        entry for entry in hass.config_entries.async_entries("music_assistant")
        if not getattr(entry, "disabled_by", None)
    ]
    if not entries:
        return []
    try:
        response = await call_with_response(
            hass,
            "music_assistant",
            "get_library",
            {
                "config_entry_id": entries[0].entry_id,
                "media_type": "artist",
                "limit": 500,
                "offset": 0,
            },
            {},
        )
    except Exception as err:  # noqa: BLE001 — Music Assistant is a boundary
        _LOGGER.debug("Music Assistant artist lookup failed: %s", err)
        return []
    items = response.get("items") if isinstance(response, dict) else []
    return [
        str(item.get("name"))
        for item in items or []
        if isinstance(item, dict) and item.get("name")
    ]


def correction_for_query(query: str, names: list[str]) -> dict[str, str] | None:
    """Return MA play data for a fuzzy-corrected artist, or None."""
    corrected = choose_artist(query, names)
    if not corrected:
        return None
    return {"media_id": corrected, "media_type": "artist"}


async def _artist_correction(
    hass: HomeAssistant, artist: bool, query: str, names: list[str]
) -> dict[str, str] | None:
    """A different library artist, or None. Tracks and albums never look up the library."""
    if not artist:
        return None
    if not names:
        names = await library_artist_names(hass)
    correction = correction_for_query(query, names)
    if not correction or correction["media_id"].casefold() == query.casefold():
        return None
    return correction


def canonical_play_data(data: dict[str, Any], names: list[str]) -> dict[str, Any]:
    """Resolve a spoken artist to the canonical library name before playback."""
    if str(data.get("media_type") or "").casefold() != "artist":
        return data
    query = str(data.get("media_id") or "")
    corrected = choose_artist(query, names)
    if not corrected or corrected.casefold() == query.casefold():
        return data
    return {**data, "media_id": corrected}


async def stop_media_playback(hass: HomeAssistant, entity_id: str) -> None:
    """Stop a wrong queue before retrying with a corrected query."""
    await hass.services.async_call(
        "media_player", "media_stop", {}, blocking=True, target={"entity_id": entity_id}
    )


MEDIA_SERVICES = {
    "HassMediaPause": "media_pause",
    "HassMediaUnpause": "media_play",
    "HassMediaNext": "media_next_track",
    "HassMediaPrevious": "media_previous_track",
    "HassMediaPlayerMute": "volume_mute",
    "HassMediaPlayerUnmute": "volume_mute",
    "HassSetVolume": "volume_set",
    "HassSetVolumeRelative": "volume_up",
}


async def run_mass(
    hass: HomeAssistant,
    name: str,
    slots: dict[str, Any],
    pack: str,
    item: dict,
    exposed: Callable[[str], bool],
) -> IntentStepResult:
    entity_id = str(slots.get("entity_id", {}).get("value") or "")
    state = hass.states.get(entity_id) if entity_id.startswith("media_player.") else None
    if state is None or not exposed(entity_id) or media_missing(state):
        return fail("mass_target_unavailable")
    if name == "MassFavorite":
        button = favorite_button(hass, entity_id)
        if not button:
            return fail("favorite_button_missing")
        try:
            await hass.services.async_call("button", "press", {"entity_id": button}, blocking=True)
        except Exception as err:  # noqa: BLE001 — HA services are a boundary
            _LOGGER.debug("Favorit für %s nicht gesetzt: %s", entity_id, err)
            return fail(str(err) or "favorite_failed")
        extra = [row] if (row := entity_from_state(state)) else None
        return ok(await spoken_after_execute(hass, pack, "default", {**item, "name": name}, extra_entities=extra))
    try:
        if name == "MassGetQueue":
            response = await call_with_response(hass, "music_assistant", "get_queue", {}, {"entity_id": entity_id})
            extra = [row] if (row := entity_from_state(state)) else None
            queue = [{"title": str(item.get("name") or item.get("title") or "")} for item in _queue_rows(response)]
            spoken = await try_engine_speech(
                hass,
                pack,
                "default",
                {**item, "name": name},
                extra_entities=extra,
                media_queue=queue,
            )
            return ok(spoken)
        if name == "MassTransferQueue":
            data = clean_service_data(slots, ["source_player", "auto_play"])
            source_player = str(data.get("source_player") or "")
            source_state = (
                hass.states.get(source_player)
                if source_player.startswith("media_player.")
                else None
            )
            if (
                source_state is None
                or source_player == entity_id
                or not exposed(source_player)
                or media_missing(source_state)
            ):
                return fail("transfer_source_unavailable")
            await hass.services.async_call(
                "music_assistant", "transfer_queue", data, blocking=True, target={"entity_id": entity_id}
            )
        elif name == "MassPlayMedia":
            data = clean_service_data(
                slots, ["media_id", "media_type", "artist", "album", "enqueue", "radio_mode", "username"]
            )
            if "radio_mode" in data:
                data["radio_mode"] = str(data["radio_mode"]).lower() == "true"
            artist = str(data.get("media_type") or "").casefold() == "artist"
            names: list[str] = []
            if artist:
                names = await library_artist_names(hass)
                data = canonical_play_data(data, names)
            query = str(data.get("media_id") or "")
            try:
                await play_mass_media(hass, entity_id, data)
            except Exception as first_err:  # noqa: BLE001 — MA search is a boundary
                correction = await _artist_correction(hass, artist, query, names)
                if correction is None:
                    raise first_err
                try:
                    await play_mass_media(hass, entity_id, {**data, **correction})
                except Exception:  # noqa: BLE001 — retry is best effort
                    raise first_err
                query = correction["media_id"]
            state = await wait_media_query_match(hass, entity_id, query, state)
            if not media_query_matches(query, state):
                correction = await _artist_correction(hass, artist, query, names)
                if correction is None:
                    return fail("mass_wrong_match")
                await stop_media_playback(hass, entity_id)
                await play_mass_media(hass, entity_id, {**data, **correction})
                state = await wait_media_query_match(hass, entity_id, correction["media_id"], state)
                if not media_query_matches(correction["media_id"], state):
                    return fail("mass_fuzzy_retry_failed")
                query = correction["media_id"]
        else:
            return fail("unsupported_mass_intent")
    except Exception as err:  # noqa: BLE001 — Music Assistant is a service boundary
        _LOGGER.debug("Music Assistant Intent %s fehlgeschlagen: %s", name, err)
        return fail(str(err) or "mass_failed")
    extra = [row] if (row := entity_from_state(state)) else None
    return ok(await spoken_after_execute(hass, pack, "default", {**item, "name": name}, extra_entities=extra))


async def call_with_response(
    hass: HomeAssistant,
    domain: str,
    service: str,
    data: dict[str, Any],
    target: dict[str, Any],
) -> Any:
    try:
        return await hass.services.async_call(
            domain, service, data, blocking=True, target=target, return_response=True
        )
    except TypeError:
        await hass.services.async_call(domain, service, data, blocking=True, target=target)
        return None


def clean_service_data(slots: dict[str, Any], names: list[str]) -> dict[str, Any]:
    data: dict[str, Any] = {}
    for name in names:
        value = slots.get(name, {}).get("value")
        if value not in (None, ""):
            data[name] = value
    return data


def media_missing(state: Any) -> bool:
    return str(getattr(state, "state", "")).lower() in {"unavailable", "unknown"}


_MEDIA_STOP = frozenset(
    {
        "a",
        "an",
        "and",
        "das",
        "dem",
        "den",
        "der",
        "des",
        "die",
        "ein",
        "eine",
        "einem",
        "einen",
        "einer",
        "or",
        "the",
        "und",
    }
)
_GENERIC_MUSIC = frozenset({"musik", "music", "lied", "song", "track", "titel", "radio"})


async def play_mass_media(hass: HomeAssistant, entity_id: str, data: dict[str, Any]) -> None:
    """Play on Music Assistant; retry without media_type when typed search fails."""
    try:
        await hass.services.async_call(
            "music_assistant", "play_media", data, blocking=True, target={"entity_id": entity_id}
        )
        return
    except Exception as err:  # Music Assistant is a service boundary; anything else is re-raised
        if "media_type" not in data:
            raise
        _LOGGER.debug("Music Assistant typed play failed for %s (%s); retry without media_type", entity_id, err)
    retry = {key: value for key, value in data.items() if key != "media_type"}
    await hass.services.async_call(
        "music_assistant", "play_media", retry, blocking=True, target={"entity_id": entity_id}
    )


def media_query_matches(query: str, state: Any) -> bool:
    """Reject fuzzy MASS hits that barely overlap the spoken search."""
    folded = " ".join(query.casefold().split())
    if not folded or folded in _GENERIC_MUSIC or "://" in folded:
        return True
    wanted = _media_tokens(folded)
    if not wanted:
        return True
    hay = _media_hay(state)
    if not hay.strip():
        # Specific search with no now-playing metadata — do not claim success.
        return False
    have = _media_tokens(hay)
    if not have:
        return False
    hits = sum(1 for token in wanted if _token_hit(token, have))
    need = max(1, (len(wanted) + 1) // 2)
    return hits >= need


def _media_hay(state: Any) -> str:
    attrs = getattr(state, "attributes", None) or {}
    if not isinstance(attrs, dict):
        return ""
    return " ".join(
        str(attrs.get(key) or "")
        for key in ("media_title", "media_artist", "media_album_name", "media_album_artist")
    ).casefold()


async def wait_media_query_match(
    hass: HomeAssistant,
    entity_id: str,
    query: str,
    state: Any,
    *,
    attempts: int = 20,
    delay: float = 0.15,
) -> Any:
    """Wait until MASS updates now-playing metadata that matches the query."""
    prev_hay = _media_hay(state)
    current = hass.states.get(entity_id) or state
    for _ in range(max(1, attempts)):
        current = hass.states.get(entity_id) or current
        hay = _media_hay(current)
        if hay.strip() and media_query_matches(query, current):
            return current
        if hay.strip() and hay != prev_hay and not media_query_matches(query, current):
            # Metadata settled on a different track — fail without more waiting.
            return current
        await asyncio.sleep(delay)
    return hass.states.get(entity_id) or current


def _media_tokens(text: str) -> set[str]:
    out: set[str] = set()
    for raw in text.replace("(", " ").replace(")", " ").replace("[", " ").replace("]", " ").split():
        token = "".join(ch for ch in raw if ch.isalnum())
        if len(token) >= 2 and token not in _MEDIA_STOP:
            out.add(token)
    return out


def _token_hit(token: str, have: set[str]) -> bool:
    if token in have:
        return True
    if len(token) < 4:
        return False
    return any(token in other or other in token for other in have if len(other) >= 4)


def _queue_rows(response: Any) -> list[dict[str, Any]]:
    if isinstance(response, list):
        return [row for row in response if isinstance(row, dict)]
    if not isinstance(response, dict):
        return []
    for key in ("items", "queue", "queue_items", "media_items"):
        nested = response.get(key)
        if isinstance(nested, list):
            return [row for row in nested if isinstance(row, dict)]
        if isinstance(nested, dict):
            found = _queue_rows(nested)
            if found:
                return found
    return []


async def start_idle_music(
    hass: HomeAssistant,
    entity_id: str,
    pack: str,
    item: dict,
    exposed: Callable[[str], bool],
) -> IntentStepResult | None:
    state = hass.states.get(entity_id) if entity_id.startswith("media_player.") else None
    if state is None or not exposed(entity_id) or media_missing(state):
        return None
    if str(getattr(state, "state", "")).lower() not in {"idle", "off", "on", "standby"}:
        return None
    if music_assistant_player(hass, entity_id):
        query = "Musik" if pack == "de" or pack.startswith("de-") else "music"
        return await run_mass(
            hass,
            "MassPlayMedia",
            {"entity_id": {"value": entity_id}, "media_id": {"value": query}},
            pack,
            {
                **item,
                "name": "MassPlayMedia",
                "slots": [*(item.get("slots") or []), {"name": "media_id", "value": query}],
            },
            exposed,
        )
    device_id = alexa_device_id(hass, entity_id)
    if not device_id:
        return None
    command = "spiel Musik" if pack == "de" or pack.startswith("de-") else "play music"
    try:
        await hass.services.async_call(
            "alexa_devices",
            "send_text_command",
            {"device_id": device_id, "text_command": command},
            blocking=True,
        )
    except Exception as err:  # noqa: BLE001 — Alexa is a service boundary
        _LOGGER.debug("Alexa-Wiedergabe für %s fehlgeschlagen: %s", entity_id, err)
        return fail(str(err) or "alexa_play_failed")
    spoken = {
        **item,
        "name": "HassMediaSearchAndPlay",
        "slots": [*(item.get("slots") or []), {"name": "name", "value": state.name}],
    }
    extra = [row] if (row := entity_from_state(state)) else None
    return ok(await spoken_after_execute(hass, pack, "default", spoken, extra_entities=extra))


def tv_request(text: str) -> bool:
    folded = f" {(text or '').casefold()} "
    return "fernseher" in folded or "television" in folded or " tv " in folded or folded.startswith(" tv")


def tv_named(entity_id: str, state: Any) -> bool:
    attrs = getattr(state, "attributes", None) or {} if state is not None else {}
    name = str(attrs.get("friendly_name") or "") if isinstance(attrs, dict) else ""
    name = name or str(getattr(state, "name", "") or "")
    blob = f"{entity_id} {name}".casefold()
    return "tv" in blob or "fernseher" in blob or "television" in blob


def registry_entry(hass: HomeAssistant, entity_id: str) -> Any:
    try:
        return entity_registry.async_get(hass).async_get(entity_id)
    except Exception:  # noqa: BLE001 — registry is a system boundary
        return None


def alexa_device_id(hass: HomeAssistant, entity_id: str) -> str:
    entry = registry_entry(hass, entity_id)
    if entry is None or getattr(entry, "platform", None) != "alexa_devices":
        return ""
    return str(getattr(entry, "device_id", "") or "")


def music_assistant_player(hass: HomeAssistant, entity_id: str) -> bool:
    if not entity_id.startswith("media_player."):
        return False
    state = hass.states.get(entity_id)
    attrs = getattr(state, "attributes", None) or {}
    if isinstance(attrs, dict) and (
        attrs.get("mass_player_type") or "music assistant" in str(attrs.get("source") or "").lower()
    ):
        return True
    entry = registry_entry(hass, entity_id)
    return bool(entry is not None and getattr(entry, "platform", None) == "music_assistant")


def favorite_button(hass: HomeAssistant, player: str) -> str:
    base = player.split(".", 1)[-1].removesuffix("_2")
    for state in hass.states.async_all("button"):
        entity_id = str(state.entity_id)
        label = f"{entity_id} {getattr(state, 'name', '')}".lower()
        if ("favorisieren" in label or "favorite" in label) and (not base or base in entity_id):
            return entity_id
    return ""
