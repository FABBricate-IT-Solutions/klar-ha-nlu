"""Run a parsed Klar intent through Home Assistant."""

from __future__ import annotations

import logging
from collections.abc import Callable
from types import SimpleNamespace
from typing import Any

from homeassistant.components.conversation import ConversationInput
from homeassistant.core import HomeAssistant
from homeassistant.helpers import intent

from .calendar_ha import CALENDAR_INTENTS, handle_calendar_intent
from .dispatch_media import (
    MEDIA_SERVICES,
    media_missing,
    music_assistant_player,
    run_mass,
    start_idle_music,
)
from .dispatch_result import IntentStepResult, fail as _fail, ok as _ok
from .dispatch_table import ENTITY_INTENTS, build_service_call
from .dispatch_timer import prepare_timer_slots, run_timer_helper
from .floor_query import (
    area_status_rooms,
    entity_area_id,
    floor_status_rooms,
    floor_temperature_rooms,
    place_status_rooms,
    resolve_floor,
)
from .intents import (
    LIST_INTENTS,
    MASS_INTENTS,
    TIMER_INTENTS,
    area_label,
    item_slots,
    list_slots,
    resolve_area,
)
from .lang_select import speak_tag
from .speech_render import spoken_after_execute
from .speech_snapshot import entity_from_state
from .weather_forecast import forecasts

_LOGGER = logging.getLogger(__name__)

# HA intent matching fails for Music Assistant / mute / volume by entity name —
# call media_player services directly instead of invoke_intent.
_SERVICE_ONLY = {
    "HassSetVolume",
    "HassSetVolumeRelative",
    "HassMediaPause",
    "HassMediaUnpause",
    "HassMediaNext",
    "HassMediaPrevious",
    "HassMediaPlayerMute",
    "HassMediaPlayerUnmute",
}
_HA_INTENT_ALIASES = {
    "HassMediaNext": "HassNext",
    "HassMediaPrevious": "HassPrevious",
}


async def handle_intent(
    hass: HomeAssistant,
    user_input: ConversationInput,
    item: dict,
    pack: str,
    assistant: str | None,
    exposed: Callable[[str], bool],
) -> IntentStepResult:
    name = item.get("name")
    if not name:
        return _fail("missing_intent")
    if name in CALENDAR_INTENTS:
        ok, speech, error = await handle_calendar_intent(
            hass, item, pack, exposed, getattr(user_input, "conversation_id", None)
        )
        if not ok:
            return _fail(error or "calendar_failed")
        return _ok(speech) if speech else _fail("speech_missing")
    slots = item_slots(item)
    entity_id = str(slots.get("entity_id", {}).get("value") or "")
    if name == "HassMediaSearchAndPlay" and music_assistant_player(hass, entity_id):
        query = str(slots.get("media_id", {}).get("value") or slots.get("search_query", {}).get("value") or "")
        if not query.strip():
            return _fail("missing_media_query")
        slots = {**slots, "media_id": {"value": query}}
        item = {**item, "name": "MassPlayMedia"}
        return await run_mass(hass, "MassPlayMedia", slots, pack, item, exposed)
    if name in MASS_INTENTS:
        return await run_mass(hass, name, slots, pack, item, exposed)
    if name in TIMER_INTENTS:
        slots, missing = prepare_timer_slots(name, slots)
        if missing:
            return _fail(missing)
        return await run_timer(hass, user_input, name, slots, pack, item, assistant)
    media_status = str(slots.get("media_status", {}).get("value") or "")
    if name == "HassGetState" and media_status:
        # Custom now-playing speech; HA has no media_status intent.
        state = hass.states.get(entity_id) if entity_id.startswith("media_player.") else None
        if state is None or not exposed(entity_id) or media_missing(state):
            return _fail("media_status_unavailable")
        extra = [row] if (row := entity_from_state(state)) else None
        spoken = await spoken_after_execute(
            hass,
            pack,
            "default",
            {**item, "name": name},
            SimpleNamespace(matched_states=[state], response_type="query_answer"),
            extra_entities=extra,
        )
        return _ok(spoken) if spoken else _fail("media_status_unavailable")
    if name == "HassGetState" and not entity_id:
        rooms = place_status_rooms(hass, slots, exposed)
        if rooms is not None:
            extra: list[dict[str, Any]] = []
            for area_name, states in rooms:
                for state in states:
                    row = entity_from_state(state)
                    if not row:
                        continue
                    row["area_name"] = area_name
                    extra.append(row)
            spoken = await spoken_after_execute(
                hass,
                pack,
                "default",
                {**item, "name": name},
                extra_entities=extra,
            )
            return _ok(spoken) if spoken else _fail("place_speech_missing")
    if name == "HassMediaUnpause" and entity_id:
        started = await start_idle_music(hass, entity_id, pack, item, exposed)
        if started is not None:
            return started
    if name in _SERVICE_ONLY:
        if not entity_id:
            return _fail("missing_entity")
        return await run_entity(hass, user_input, name, entity_id, slots, pack, item, exposed)
    # Slot intents need a named entity; generic on/off may still be area-wide via HA.
    # HassLightSet is the exception: an area/floor target fans out per bulb below.
    if name == "HassLightSet" and not entity_id:
        return await light_set_place(hass, user_input, slots, pack, item, exposed)
    _needs_entity = {
        "HassFanSetSpeed",
        "HassSetPosition",
        "HassStopMoving",
        "HassVacuumStart",
        "HassVacuumReturnToBase",
    }
    if name in _needs_entity and not entity_id:
        return _fail("missing_entity")
    if entity_id and name in ENTITY_INTENTS:
        return await run_entity(hass, user_input, name, entity_id, slots, pack, item, exposed)
    if name == "HassClimateSetTemperature":
        return await climate_set(hass, user_input, slots, pack, item, exposed)
    if entity_id:
        if not exposed(entity_id):
            return _fail("entity_not_exposed")
        state = hass.states.get(entity_id)
        if state is None:
            return _fail("entity_unavailable")
        domain = entity_id.split(".", 1)[0]
        if domain == "media_player" and media_missing(state):
            return _fail("media_unavailable")
        slots["name"] = {"value": state.name}
        slots.setdefault("domain", {"value": domain})
        slots.pop("area", None)
    if name in LIST_INTENTS:
        name, slots = list_slots(hass, name, slots)
    if name == "HassClimateGetTemperature":
        return await climate_query(hass, user_input, item, slots, pack, assistant, exposed)
    if name == "HassGetState" and slots.get("device_class", {}).get("value") == "temperature":
        slots.pop("domain", None)
        first = await invoke_intent(hass, user_input, name, slots, pack, item, assistant)
        if first.ok:
            return first
        return await climate_query(hass, user_input, item, slots, pack, assistant, exposed)
    if "area" in slots and "entity_id" not in slots:
        slots, item = bind_area_name(hass, slots, item)
    return await invoke_intent(hass, user_input, _HA_INTENT_ALIASES.get(name, name), slots, pack, item, assistant)


async def run_timer(
    hass: HomeAssistant,
    user_input: ConversationInput,
    name: str,
    slots: dict[str, Any],
    pack: str,
    item: dict,
    assistant: str | None,
) -> IntentStepResult:
    device_id = getattr(user_input, "device_id", None)
    satellite_id = getattr(user_input, "satellite_id", None)
    ha_result: IntentStepResult | None = None
    if device_id or satellite_id:
        ha_result = await invoke_intent(hass, user_input, name, slots, pack, item, assistant)
        if ha_result.ok:
            return ha_result
    helper = await run_timer_helper(hass, name, slots, pack, item)
    if helper.ok:
        return helper
    return ha_result or helper


def bind_area_name(hass: HomeAssistant, slots: dict[str, Any], item: dict) -> tuple[dict[str, Any], dict]:
    area_id = str(slots.get("area", {}).get("value") or "")
    if not area_id:
        return slots, item
    label = area_label(hass, area_id)
    if not label:
        return slots, item
    slots = {**slots, "area": {"value": label}}
    existing = item.get("slots") or []
    if any(isinstance(slot, dict) and slot.get("name") == "area_name" for slot in existing):
        return slots, item
    return slots, {**item, "slots": [*existing, {"name": "area_name", "value": label}]}


def _with_slot(item: dict, name: str, value: str) -> dict:
    slots = list(item.get("slots") or [])
    if any(isinstance(slot, dict) and slot.get("name") == name for slot in slots):
        return item
    return {**item, "slots": [*slots, {"name": name, "value": value}]}


async def climate_query(
    hass: HomeAssistant,
    user_input: ConversationInput,
    item: dict,
    slots: dict[str, Any],
    pack: str,
    assistant: str | None,
    exposed: Callable[[str], bool],
) -> IntentStepResult:
    entity_id = str(slots.get("entity_id", {}).get("value") or "")
    floor_key = str(slots.get("floor", {}).get("value") or "")
    if not entity_id and floor_key:
        rooms = floor_temperature_rooms(hass, floor_key, exposed)
        extra: list[dict[str, Any]] = []
        for area_name, states in rooms:
            for state in states:
                row = entity_from_state(state)
                if not row:
                    continue
                row["area_name"] = area_name
                extra.append(row)
        spoken = await spoken_after_execute(
            hass,
            pack,
            "default",
            {**_with_slot(item, "floor", floor_key), "name": "HassClimateGetTemperature"},
            extra_entities=extra,
        )
        return _ok(spoken) if spoken else _fail("place_speech_missing")
    state = hass.states.get(entity_id) if entity_id else None
    shaped = {key: val for key, val in slots.items() if key not in {"entity_id", "domain", "device_class"}}
    if entity_id and state is not None:
        shaped["name"] = {"value": state.name}
        if room_id := entity_area_id(hass, entity_id):
            if label := area_label(hass, room_id):
                item = _with_slot(item, "area_name", label)
    elif "area" in shaped:
        shaped, item = bind_area_name(hass, shaped, item)
    first = await invoke_intent(hass, user_input, "HassClimateGetTemperature", shaped, pack, item, assistant)
    if first.ok:
        return first
    states: list[Any] = []
    if state is not None and entity_id and exposed(entity_id):
        states = [state]
    else:
        area_key = str(slots.get("area", {}).get("value") or "")
        states = [item_state for item_state in climate_states_in_area(hass, area_key) if exposed(item_state.entity_id)]
    if not states:
        return first
    spoken = await spoken_after_execute(
        hass,
        pack,
        "default",
        {**item, "name": "HassClimateGetTemperature"},
        SimpleNamespace(
            matched_states=states,
            unmatched_states=[],
            success_results=[],
            response_type="query_answer",
        ),
    )
    return _ok(spoken) if spoken else first


def climate_states_in_area(hass: HomeAssistant, area_key: str) -> list[Any]:
    if not area_key:
        return []
    area = resolve_area(hass, area_key)
    if area is None:
        return []
    return [
        state
        for state in hass.states.async_all("climate")
        if entity_area_id(hass, str(state.entity_id)) == str(area.id)
    ]


def intent_query_text(_user_input: ConversationInput, name: str, _slots: dict[str, Any]) -> str:
    """Klar owns today/tomorrow/rain from get_forecasts. HA GetState only needs the intent name."""
    return name


def _ha_slots(name: str, slots: dict[str, Any]) -> dict[str, Any]:
    if name != "HassGetState":
        return slots
    return {key: value for key, value in slots.items() if key not in {"weather_ask", "weather_day", "weather_part", "response"}}


def _weather_entity(name: str, slots: dict[str, Any]) -> str:
    entity_id = str(slots.get("entity_id", {}).get("value") or "")
    domain = str(slots.get("domain", {}).get("value") or "")
    if name == "HassGetState" and (domain == "weather" or entity_id.startswith("weather.")):
        return entity_id
    return ""


async def invoke_intent(
    hass: HomeAssistant,
    user_input: ConversationInput,
    name: str,
    slots: dict[str, Any],
    pack: str,
    item: dict,
    assistant: str | None,
) -> IntentStepResult:
    try:
        handled = await intent.async_handle(
            hass,
            "klar_nlu",
            name,
            _ha_slots(name, slots),
            intent_query_text(user_input, name, slots),
            user_input.context,
            speak_tag(pack),
            assistant=assistant,
            device_id=getattr(user_input, "device_id", None),
            satellite_id=getattr(user_input, "satellite_id", None),
        )
    except Exception as err:  # noqa: BLE001 — HA intent system is a boundary
        _LOGGER.debug("Intent %s nicht ausgeführt: %s", name, err)
        return _fail(str(err) or name)
    entity_id = _weather_entity(name, slots)
    daily, hourly = await forecasts(hass, entity_id) if entity_id else ([], [])
    return _ok(
        await spoken_after_execute(hass, pack, "default", {**item, "name": name}, handled, forecast=daily, hourly=hourly)
    )


async def run_entity(
    hass: HomeAssistant,
    user_input: ConversationInput,
    name: str,
    entity_id: str,
    slots: dict[str, Any],
    pack: str,
    item: dict,
    exposed: Callable[[str], bool],
) -> IntentStepResult:
    state = hass.states.get(entity_id)
    if "." not in entity_id or state is None:
        return _fail("entity_unavailable")
    if not exposed(entity_id):
        return _fail("entity_not_exposed")
    domain = entity_id.split(".", 1)[0]
    if domain == "media_player" and media_missing(state):
        return _fail("media_unavailable")
    if domain == "media_player" and name in MEDIA_SERVICES:
        data: dict[str, Any] = {"entity_id": entity_id}
        service = MEDIA_SERVICES[name]
        if name == "HassSetVolume":
            try:
                data["volume_level"] = max(0.0, min(1.0, float(slots["volume_level"]["value"]) / 100.0))
            except (KeyError, TypeError, ValueError):
                return _fail("invalid_volume")
        elif name == "HassSetVolumeRelative":
            step = str(slots.get("volume_step", {}).get("value") or "")
            service = "volume_down" if step == "down" else "volume_up"
        elif name in {"HassMediaPlayerMute", "HassMediaPlayerUnmute"}:
            data["is_volume_muted"] = name == "HassMediaPlayerMute"
    else:
        built = build_service_call(domain, name, entity_id, slots, state)
        if built is None:
            if name == "HassClimateSetTemperature":
                return _fail("invalid_temperature")
            return _fail("unsupported_service")
        service, data = built
    try:
        await hass.services.async_call(
            domain,
            service,
            data,
            blocking=True,
            context=getattr(user_input, "context", None),
        )
    except Exception as err:  # noqa: BLE001 — HA services are a boundary
        _LOGGER.debug("Gerät %s nicht geschaltet: %s", entity_id, err)
        return _fail(str(err) or "service_failed")
    state = hass.states.get(entity_id)
    attrs = getattr(state, "attributes", None) or {}
    pretty = ""
    if isinstance(attrs, dict):
        pretty = str(attrs.get("friendly_name") or "")
    pretty = pretty or str(getattr(state, "name", None) or "")
    spoken = {**item, "name": name, "slots": [*(item.get("slots") or []), {"name": "name", "value": pretty}]}
    extra = [row] if (row := entity_from_state(state)) else None
    return _ok(await spoken_after_execute(hass, pack, "default", spoken, extra_entities=extra))


async def light_set_place(
    hass: HomeAssistant,
    user_input: ConversationInput,
    slots: dict[str, Any],
    pack: str,
    item: dict,
    exposed: Callable[[str], bool],
) -> IntentStepResult:
    """Fan HassLightSet out across an area/floor: one light.turn_on per bulb.

    Entity-targeted HassLightSet goes through run_entity; without an entity_id
    the engine's area/floor slot resolves here instead. Service data comes
    from the same build_service_call table as the single-entity path, so the
    warm-white kelvin mapping and brightness steps behave identically.
    """
    area_key = str(slots.get("area", {}).get("value") or "")
    floor_key = str(slots.get("floor", {}).get("value") or "")
    if not area_key and not floor_key:
        return _fail("missing_entity")
    rooms: list[tuple[str, list[Any]]] = []
    if area_key:
        rooms = area_status_rooms(hass, area_key, "light", exposed)
    elif floor_key:
        rooms = floor_status_rooms(hass, floor_key, "light", exposed)
    targets = [state for _area_name, states in rooms for state in states]
    if not targets:
        return _fail("no_lights_in_area")
    succeeded = False
    last_error = "light_unavailable"
    for state in targets:
        entity_id = str(state.entity_id)
        built = build_service_call("light", "HassLightSet", entity_id, slots, state)
        if built is None:
            continue
        service, data = built
        try:
            await hass.services.async_call(
                "light",
                service,
                data,
                blocking=True,
                context=getattr(user_input, "context", None),
            )
        except Exception as err:  # noqa: BLE001 — HA services are a boundary
            _LOGGER.debug("Gerät %s nicht geschaltet: %s", entity_id, err)
            last_error = str(err) or "service_failed"
            continue
        succeeded = True
    if not succeeded:
        return _fail(last_error)
    spoken_item = item
    if area_key:
        _, spoken_item = bind_area_name(hass, slots, item)
    elif floor_key:
        floor = resolve_floor(hass, floor_key)
        label = str(getattr(floor, "name", None) or "") if floor is not None else ""
        if label:
            spoken_item = _with_slot(item, "area_name", label)
    # No entity rows on purpose: the engine's pretty_where falls back to the
    # first row's entity name ("Guest Bathroom 2 is blue"), which misstates an
    # area-wide action. With an empty list the area_name slot drives the
    # speech instead ("the light in the guest bathroom is blue"). Rows carry
    # nothing the HassLightSet template reads besides names.
    spoken = await spoken_after_execute(
        hass,
        pack,
        "default",
        {**spoken_item, "name": "HassLightSet"},
        extra_entities=[],
    )
    return _ok(spoken) if spoken else _fail("speech_missing")


async def climate_set(
    hass: HomeAssistant,
    user_input: ConversationInput,
    slots: dict[str, Any],
    pack: str,
    item: dict,
    exposed: Callable[[str], bool],
) -> IntentStepResult:
    area_key = str(slots.get("area", {}).get("value") or "")
    states = [state for state in climate_states_in_area(hass, area_key) if exposed(state.entity_id)]
    if not states:
        return _fail("climate_unavailable")
    first_ok: IntentStepResult | None = None
    last = _fail("climate_unavailable")
    for state in states:
        last = await run_entity(
            hass, user_input, "HassClimateSetTemperature", state.entity_id, slots, pack, item, exposed
        )
        if last.ok and first_ok is None:
            first_ok = last
    return first_ok or last
