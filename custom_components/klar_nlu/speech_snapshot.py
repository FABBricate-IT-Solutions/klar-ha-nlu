"""Build the post-execute HA state snapshot. Engine interpolates; Python does not invent values."""

from __future__ import annotations

from typing import Any

SNAPSHOT_SCHEMA = "1"
MAX_ENTITIES = 96
MAX_EVENTS = 16
MAX_QUEUE = 8
MAX_FORECAST = 8
MAX_HOURLY = 48
MAX_ATTR = 256
ALLOWED_ATTRS = (
    "current_temperature",
    "temperature",
    "temperature_unit",
    "unit_of_measurement",
    "hvac_action",
    "hvac_mode",
    "volume_level",
    "is_volume_muted",
    "media_title",
    "media_artist",
    "media_album_name",
    "brightness",
    "rgb_color",
    "hs_color",
    "color_temp_kelvin",
    "color_mode",
)


def build_snapshot(
    *,
    language: str,
    personality: str,
    now: str,
    intent: dict[str, Any],
    outcome: str,
    entities: list[dict[str, Any]] | None = None,
    calendar_events: list[dict[str, Any]] | None = None,
    media_queue: list[dict[str, Any]] | None = None,
    forecast: list[dict[str, Any]] | None = None,
    hourly: list[dict[str, Any]] | None = None,
    unit_system: str = "metric",
    speaker: str | None = None,
    utterance: str | None = None,
) -> dict[str, Any]:
    snap = {
        "schema_version": SNAPSHOT_SCHEMA,
        "language": language,
        "personality": personality or "default",
        "unit_system": "imperial" if unit_system == "imperial" else "metric",
        "now": now,
        "intent": {
            "name": str(intent.get("name") or ""),
            "slots": [
                {"name": str(slot.get("name") or ""), "value": str(slot.get("value") or "")}
                for slot in (intent.get("slots") or [])
                if isinstance(slot, dict) and slot.get("name")
            ][:16],
        },
        "outcome": outcome,
        "entities": [
            _entity(row, "imperial" if unit_system == "imperial" else "metric")
            for row in (entities or [])[:MAX_ENTITIES]
        ],
        "calendar_events": [
            {"summary": str(row.get("summary") or "")[:128], "start": str(row.get("start") or "")[:64]}
            for row in (calendar_events or [])[:MAX_EVENTS]
            if isinstance(row, dict)
        ],
        "media_queue": [
            {"title": str(row.get("title") or "")[:128]}
            for row in (media_queue or [])[:MAX_QUEUE]
            if isinstance(row, dict)
        ],
        "forecast": [_forecast(row) for row in (forecast or [])[:MAX_FORECAST] if isinstance(row, dict)],
        "hourly": [_forecast(row) for row in (hourly or [])[:MAX_HOURLY] if isinstance(row, dict)],
    }
    if speaker and str(speaker).strip():
        snap["speaker"] = str(speaker).strip()[:64]
    if utterance and str(utterance).strip():
        snap["utterance"] = str(utterance).strip()[:256]
    return snap


def _num(value: Any) -> float | None:
    if isinstance(value, bool) or value is None:
        return None
    if isinstance(value, (int, float)):
        return float(value)
    return None


def _forecast(row: dict[str, Any]) -> dict[str, Any]:
    out = {
        "datetime": str(row.get("datetime") or "")[:64],
        "condition": str(row.get("condition") or "")[:64],
        "temperature": _num(row.get("temperature")),
        "templow": _num(row.get("templow")),
        "precipitation": _num(row.get("precipitation")),
        "precipitation_probability": _num(row.get("precipitation_probability")),
    }
    unit = str(row.get("temperature_unit") or "")
    if unit:
        out["temperature_unit"] = unit[:16]
    return out


def _entity(row: dict[str, Any], unit_system: str = "metric") -> dict[str, Any]:
    raw_attrs = row.get("attributes") if isinstance(row.get("attributes"), dict) else {}
    attrs: dict[str, Any] = {}
    for key in ALLOWED_ATTRS:
        if key not in raw_attrs:
            continue
        value = raw_attrs[key]
        if isinstance(value, str):
            attrs[key] = value[:MAX_ATTR]
        elif isinstance(value, (int, float, bool)) or value is None:
            attrs[key] = value
        elif isinstance(value, (list, tuple)) and key in {"rgb_color", "hs_color"}:
            nums = [float(x) for x in value[:4] if isinstance(x, (int, float)) and not isinstance(x, bool)]
            if nums:
                attrs[key] = nums
        elif key in {"temperature_unit", "unit_of_measurement"}:
            attrs[key] = str(value)[:MAX_ATTR]
    # H-05: HA climate states often omit temperature_unit once values are in home units.
    if "temperature_unit" not in attrs and any(key in attrs for key in ("current_temperature", "temperature")):
        attrs["temperature_unit"] = "°F" if unit_system == "imperial" else "°C"
    return {
        "entity_id": str(row.get("entity_id") or "")[:128],
        "name": str(row.get("name") or "")[:128],
        "domain": str(row.get("domain") or "")[:32],
        "state": str(row.get("state") or "")[:64],
        "area": _opt(row.get("area")),
        "area_name": _opt(row.get("area_name")),
        "device_class": _opt(row.get("device_class")),
        "attributes": attrs,
    }


def _opt(value: Any) -> str | None:
    if value is None:
        return None
    text = str(value).strip()
    return text[:128] if text else None


def entities_from_handled(
    handled: Any,
    item: dict[str, Any] | None = None,
    hass: Any = None,
) -> list[dict[str, Any]]:
    slots = {
        str(slot.get("name") or ""): str(slot.get("value") or "")
        for slot in (item or {}).get("slots") or []
        if isinstance(slot, dict)
    }
    states = list(getattr(handled, "matched_states", None) or [])
    filtered_list = slots.get("response") == "list"
    # Device-class lists: keep unmatched too so speech can tell "none open" from
    # "no sensors visible" (P-17). State filtering stays in the engine renderer.
    device_class_list = filtered_list and bool(slots.get("device_class"))
    if device_class_list:
        seen = {getattr(state, "entity_id", None) for state in states}
        for state in list(getattr(handled, "unmatched_states", None) or []):
            entity_id = getattr(state, "entity_id", None)
            if entity_id not in seen:
                states.append(state)
                seen.add(entity_id)
    elif not states and not filtered_list:
        states = list(getattr(handled, "unmatched_states", None) or [])
    rows = [_state_row(state) for state in states]
    rows = [row for row in rows if row]
    if not rows:
        entity_id = slots.get("entity_id") or ""
        if entity_id:
            domain = entity_id.split(".", 1)[0]
            rows = [
                {
                    "entity_id": entity_id,
                    "name": slots.get("name") or "",
                    "domain": domain,
                    "state": "",
                    "area": slots.get("area") or None,
                    "area_name": slots.get("area_name") or None,
                    "device_class": slots.get("device_class") or None,
                    "attributes": {},
                }
            ]
    return hydrate_from_hass(hass, rows)


def hydrate_from_hass(hass: Any, rows: list[dict[str, Any]]) -> list[dict[str, Any]]:
    states = getattr(hass, "states", None) if hass is not None else None
    getter = getattr(states, "get", None)
    if not callable(getter):
        return rows
    out: list[dict[str, Any]] = []
    for row in rows:
        if row.get("state") and row.get("name") and row.get("attributes"):
            out.append(row)
            continue
        entity_id = str(row.get("entity_id") or "")
        state = getter(entity_id) if entity_id else None
        live = _state_row(state) if state is not None else None
        out.append(live or row)
    return out


def entity_from_state(state: Any) -> dict[str, Any] | None:
    return _state_row(state)


def _state_row(state: Any) -> dict[str, Any] | None:
    entity_id = str(getattr(state, "entity_id", "") or "")
    if not entity_id:
        return None
    attrs = getattr(state, "attributes", None) or {}
    if not isinstance(attrs, dict):
        attrs = {}
    name = str(attrs.get("friendly_name") or getattr(state, "name", "") or "")
    domain = entity_id.split(".", 1)[0]
    device_class = str(attrs.get("device_class") or "").strip() or None
    return {
        "entity_id": entity_id,
        "name": name,
        "domain": domain,
        "state": str(getattr(state, "state", "") or ""),
        "device_class": device_class,
        "attributes": attrs,
    }
