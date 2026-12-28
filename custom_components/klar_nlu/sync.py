"""Push live Home Assistant registries to the Klar engine."""

from __future__ import annotations

import asyncio
import hashlib
import json
import logging
from typing import Any

from aiohttp import ClientError, ClientTimeout
from homeassistant.components.homeassistant.exposed_entities import async_should_expose
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import Event, HomeAssistant, callback
from homeassistant.helpers import area_registry, device_registry, entity_registry, floor_registry, label_registry
from homeassistant.helpers import issue_registry as ir
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.helpers.event import async_track_state_change_event

from .asr_boost import export_asr_boost
from .addon_host import async_refresh_klar_hosts
from .const import (
    CONF_ASSIST_FILTER,
    DEFAULT_ASSIST_FILTER,
    DEFAULT_URL,
    CONF_URL,
    DOMAIN,
    engine_headers,
    engine_url_candidates,
)

_LOGGER = logging.getLogger(__name__)
_EVENTS = (
    "entity_registry_updated",
    "device_registry_updated",
    "area_registry_updated",
    "floor_registry_updated",
    "label_registry_updated",
    "exposed_entities_updated",
)
_DEBOUNCE_S = 0.6
_STATE_DEBOUNCE_S = 3.0
_PUSH_EVERY_S = 900.0  # rare safety reconcile; steady state is event-driven + hash-diffed
_RETRY_S = 15.0
_ID_CAP = 128
_NAME_CAP = 256
_ALIAS_CHARS = 128  # engine MAX_ALIAS_CHARS; longer aliases used to drop the whole snapshot (R-10)
_ALIAS_CAP = 32
_ENTITY_CAP = 4096
_DEVICE_CAP = 2048
_AREA_CAP = 256
_FLOOR_CAP = 64
_LABEL_CAP = 256
_ASSIST_CAP = 4096
_KEEP_DOMAINS = frozenset(
    {
        "light",
        "switch",
        "climate",
        "fan",
        "cover",
        "scene",
        "script",
        "vacuum",
        "media_player",
        "lock",
        "timer",
        "todo",
        "calendar",
        "weather",
    }
)
_HOME_SCHEMA = "1"


class HomeGraphSync:
    """Push a versioned home-graph snapshot after setup and registry changes."""

    def __init__(self, hass: HomeAssistant, entry: ConfigEntry, url: str, token: str | None) -> None:
        self.hass = hass
        self._entry = entry
        self._url = url.rstrip("/")
        self._token = token
        self._unsubs: list[Any] = []
        self._state_unsub: Any = None
        self._tracked_ids: frozenset[str] = frozenset()
        self._started = False
        self._debounce: asyncio.TimerHandle | None = None
        self._tick: asyncio.Task[None] | None = None
        self._push_lock = asyncio.Lock()
        self._last_digest: str | None = None
        self._last_structure_digest: str | None = None
        self._synced_ids: set[str] = set()
        self._last_ok = True

    async def async_start(self) -> None:
        self._started = True
        self._last_ok = await self.async_push(force=True)
        for event in _EVENTS:
            self._unsubs.append(self.hass.bus.async_listen(event, self._on_change))
        self._sync_state_tracker()
        create_bg = getattr(self.hass, "async_create_background_task", None)
        if create_bg is not None:
            self._tick = create_bg(self._loop(), "klar_nlu_home_sync")
        else:
            self._tick = self.hass.async_create_task(self._loop())

    async def async_stop(self) -> None:
        self._started = False
        if self._debounce is not None:
            self._debounce.cancel()
            self._debounce = None
        if self._tick is not None:
            self._tick.cancel()
            try:
                await self._tick
            except asyncio.CancelledError:
                pass
            self._tick = None
        if self._state_unsub is not None:
            self._state_unsub()
            self._state_unsub = None
        self._tracked_ids = frozenset()
        while self._unsubs:
            self._unsubs.pop()()

    def _sync_state_tracker(self) -> None:
        if not self._started:
            return
        want = frozenset(self._synced_ids)
        if want == self._tracked_ids:
            return
        if self._state_unsub is not None:
            self._state_unsub()
            self._state_unsub = None
        self._tracked_ids = want
        if want:
            self._state_unsub = async_track_state_change_event(self.hass, sorted(want), self._on_state_change)

    async def _loop(self) -> None:
        delay = _PUSH_EVERY_S if self._last_ok else _RETRY_S
        while True:
            await asyncio.sleep(delay)
            ok = await self.async_push(force=not self._last_ok)
            self._last_ok = ok
            delay = _PUSH_EVERY_S if ok else _RETRY_S

    @callback
    def _on_change(self, _event: Event) -> None:
        self._arm_debounce(_DEBOUNCE_S)

    @callback
    def _on_state_change(self, event: Event) -> None:
        data = getattr(event, "data", None)
        if not isinstance(data, dict):
            return
        if _state_signature(data.get("old_state")) == _state_signature(data.get("new_state")):
            return
        self._arm_debounce(_STATE_DEBOUNCE_S)

    def _arm_debounce(self, delay_s: float) -> None:
        if self._debounce is not None:
            self._debounce.cancel()
        self._debounce = self.hass.loop.call_later(delay_s, self._schedule)

    def _schedule(self) -> None:
        self._debounce = None
        self.hass.async_create_task(self.async_push())

    async def async_push(self, *, force: bool = False) -> bool:
        async with self._push_lock:
            snapshot = self.build_snapshot()
            self._synced_ids = {row["entity_id"] for row in snapshot["entities"]}
            self._sync_state_tracker()
            digest = _snapshot_digest(snapshot)
            if not force and digest == self._last_digest:
                return True
            await async_refresh_klar_hosts(self.hass)
            session = async_get_clientsession(self.hass)
            headers = engine_headers(self._token)
            last_err: Exception | None = None
            for base in engine_url_candidates(self._url):
                try:
                    async with session.post(
                        f"{base}/api/v2/home",
                        json=snapshot,
                        headers=headers,
                        timeout=ClientTimeout(total=8),
                    ) as resp:
                        if resp.status >= 400:
                            _LOGGER.warning("Klar home snapshot rejected: %s", resp.status)
                            ir.async_create_issue(
                                self.hass,
                                DOMAIN,
                                "sync_rejected",
                                is_fixable=False,
                                severity=ir.IssueSeverity.WARNING,
                                translation_key="sync_rejected",
                                translation_placeholders={"status": str(resp.status)},
                            )
                            self._last_ok = False
                            return False
                        ir.async_delete_issue(self.hass, DOMAIN, "sync_rejected")
                        self._last_digest = digest
                        self._last_ok = True
                        struct_digest = _structure_digest(snapshot)
                        if struct_digest != self._last_structure_digest:
                            self._last_structure_digest = struct_digest
                            await self._refresh_asr_boost()
                        return True
                except (ClientError, TimeoutError, OSError) as err:
                    last_err = err
                    continue
            if last_err is not None:
                _LOGGER.debug("Klar home snapshot not pushed: %s", last_err)
            self._last_ok = False
            return False

    async def _refresh_asr_boost(self) -> None:
        """Keep wyoming --initial-prompt file in sync after graph changes."""
        language = str(getattr(self.hass.config, "language", None) or "").strip() or None
        try:
            await export_asr_boost(self.hass, self._entry, language=language)
        except Exception as err:  # noqa: BLE001 — boost export must not break home sync
            _LOGGER.debug("Klar asr_boost refresh skipped: %s", err)

    def build_snapshot(self) -> dict[str, Any]:
        er = entity_registry.async_get(self.hass)
        dr = device_registry.async_get(self.hass)
        ar = area_registry.async_get(self.hass)
        fr = floor_registry.async_get(self.hass)
        lr = label_registry.async_get(self.hass)
        assist_filter = self._entry.options.get(CONF_ASSIST_FILTER, DEFAULT_ASSIST_FILTER)
        entities = [_entity(self.hass, entry) for entry in er.entities.values() if not getattr(entry, "disabled_by", None)]
        # H-23: entities that only have a state (no registry row yet) still belong in the graph.
        known = {row["entity_id"] for row in entities}
        states = getattr(self.hass, "states", None)
        async_all = getattr(states, "async_all", None) if states is not None else None
        if callable(async_all):
            for state in async_all():
                entity_id = str(getattr(state, "entity_id", "") or "")
                if not entity_id or entity_id in known:
                    continue
                entities.append(_state_entity(state))
                known.add(entity_id)
        assist_ids: set[str] = set()
        if assist_filter:
            assist_ids = {
                entry.entity_id
                for entry in er.entities.values()
                if not getattr(entry, "disabled_by", None) and _exposed(self.hass, entry.entity_id)
            }
        # R-10: filter domains/Assist (and conversation agents), then cap — never push a
        # snapshot the engine would reject for size alone. Cap after Assist inclusion so
        # conversation.* / exposed Assist rows are not dropped by the entity budget.
        filtered = [
            row
            for row in entities
            if _keep_synced_entity(row["entity_id"], assist_ids)
        ]
        priority = [row for row in filtered if _assist_priority(row["entity_id"], assist_ids)]
        others = [row for row in filtered if not _assist_priority(row["entity_id"], assist_ids)]
        keep_priority = priority[:_ENTITY_CAP]
        entities = keep_priority + others[: max(0, _ENTITY_CAP - len(keep_priority))]
        # D-15: engine treats a missing assist list as empty (nothing exposed). Always send
        # an explicit list — exposed-only when the filter is on, else every kept entity.
        if assist_filter:
            assist = [row["entity_id"] for row in entities if row["entity_id"] in assist_ids][:_ASSIST_CAP]
        else:
            assist = [row["entity_id"] for row in entities][:_ASSIST_CAP]
        devices = [_device(device) for device in dr.devices.values()][:_DEVICE_CAP]
        areas = [_area(area) for area in ar.areas.values()][:_AREA_CAP]
        floors = [_floor(floor) for floor in fr.floors.values()][:_FLOOR_CAP]
        labels = [_label(label) for label in lr.labels.values()][:_LABEL_CAP]
        return {
            "schema_version": _HOME_SCHEMA,
            "entities": entities,
            "devices": devices,
            "areas": areas,
            "floors": floors,
            "labels": labels,
            "assist": assist,
            "registered_intents": _registered_intents(self.hass),
        }


def _registered_intents(hass: HomeAssistant) -> list[str]:
    try:
        from .intents import registered_intent_names

        return sorted(registered_intent_names(hass))[:64]
    except Exception:  # noqa: BLE001 — intent registry is a system boundary
        return []


def _exposed(hass: HomeAssistant, entity_id: str) -> bool:
    try:
        return bool(async_should_expose(hass, "conversation", entity_id))
    except Exception:  # noqa: BLE001 — expose store is a system boundary
        return False


def _assist_priority(entity_id: str, assist_ids: set[str]) -> bool:
    domain = entity_id.split(".", 1)[0]
    return domain == "conversation" or entity_id in assist_ids


def _keep_synced_entity(entity_id: str, assist_ids: set[str]) -> bool:
    domain = entity_id.split(".", 1)[0]
    return domain in _KEEP_DOMAINS or _assist_priority(entity_id, assist_ids)


_LIVE_STATE_ATTRS = (
    "current_temperature",
    "temperature",
    "target_temp_low",
    "target_temp_high",
    "hvac_action",
    "hvac_mode",
    "brightness",
    "color_temp_kelvin",
    "unit_of_measurement",
    "current_position",
    "current_tilt_position",
    "humidity",
    "current_humidity",
    "battery_level",
    "media_title",
    "volume_level",
    "is_volume_muted",
    "percentage",
    "preset_mode",
)


def _state_signature(state_obj: Any) -> tuple[str | None, tuple[tuple[str, Any], ...]]:
    probe: dict[str, Any] = {}
    _attach_live_state(probe, state_obj)
    attrs = probe.get("attributes")
    items = tuple(sorted(attrs.items())) if isinstance(attrs, dict) else ()
    return probe.get("state"), items


def _snapshot_digest(snapshot: dict[str, Any]) -> str:
    raw = json.dumps(snapshot, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return hashlib.sha256(raw).hexdigest()


def _structure_digest(snapshot: dict[str, Any]) -> str:
    stripped = {
        **snapshot,
        "entities": [
            {k: v for k, v in row.items() if k not in ("state", "attributes")}
            for row in snapshot.get("entities", [])
        ],
    }
    return _snapshot_digest(stripped)


def _attach_live_state(record: dict[str, Any], state_obj: Any) -> None:
    if state_obj is None:
        return
    raw_state = getattr(state_obj, "state", None)
    if isinstance(raw_state, str) and raw_state.strip():
        record["state"] = _cap(raw_state.strip(), 64)
    attrs = getattr(state_obj, "attributes", None)
    if not isinstance(attrs, dict):
        return
    compact: dict[str, Any] = {}
    for key in _LIVE_STATE_ATTRS:
        if len(compact) >= 12:
            break
        val = attrs.get(key)
        if val is None:
            continue
        if isinstance(val, bool):
            compact[key] = val
        elif isinstance(val, (int, float)):
            compact[key] = round(val, 2) if isinstance(val, float) else val
        elif isinstance(val, str) and val.strip():
            compact[key] = _cap(val.strip(), 96)
    if compact:
        record["attributes"] = compact


def _state_entity(state: Any) -> dict[str, Any]:
    entity_id = _cap(str(getattr(state, "entity_id", "") or ""), _ID_CAP)
    attrs = getattr(state, "attributes", None) or {}
    name = _opt(attrs.get("friendly_name"), _NAME_CAP) or entity_id
    record = {
        "entity_id": entity_id,
        "name": name,
        "original_name": name,
        "has_entity_name": False,
        "area_id": None,
        "device_id": None,
        "platform": None,
        "aliases": [],
        "labels": [],
        "disabled": False,
    }
    device_class = attrs.get("device_class")
    if isinstance(device_class, str) and device_class:
        record["device_class"] = _cap(device_class, _ID_CAP)
    _attach_live_state(record, state)
    return record


def _entity(hass: HomeAssistant, entry: Any) -> dict[str, Any]:
    short = _opt(getattr(entry, "name", None), _NAME_CAP)
    # 2026.11 stores only the entity part in `name` and builds "device entity" for Assist.
    full = _registry_name(hass, entry)
    name = full or short
    aliases = _entity_aliases(hass, entry)
    if full and full != short:
        for extra in (
            short,
            _opt(getattr(entry, "original_name", None), _NAME_CAP),
            _opt(getattr(entry, "compat_name", None), _NAME_CAP),
        ):
            if extra and extra != name and extra not in aliases and len(aliases) < _ALIAS_CAP:
                aliases.append(extra)
    area = _opt(getattr(entry, "area_id", None), _ID_CAP) or _opt(_device_area(hass, getattr(entry, "device_id", None)), _ID_CAP)
    entity_id = _cap(getattr(entry, "entity_id", ""), _ID_CAP)
    record = {
        "entity_id": entity_id,
        "name": name,
        "original_name": _opt(getattr(entry, "original_name", None), _NAME_CAP),
        "has_entity_name": bool(getattr(entry, "has_entity_name", False)),
        "area_id": area,
        "device_id": _opt(getattr(entry, "device_id", None), _ID_CAP),
        "platform": _opt(getattr(entry, "platform", None), _ID_CAP),
        "aliases": aliases,
        "labels": _aliases(getattr(entry, "labels", None)),
        "disabled": False,
    }
    # The user's class wins over the integration's. A garage door, a gate and a door are
    # ways into the home; the engine asks before it moves one.
    device_class = getattr(entry, "device_class", None) or getattr(entry, "original_device_class", None)
    if isinstance(device_class, str) and device_class:
        record["device_class"] = _cap(device_class, _ID_CAP)
    states = getattr(hass, "states", None)
    getter = getattr(states, "get", None) if states is not None else None
    if callable(getter) and entity_id:
        try:
            _attach_live_state(record, getter(entity_id))
        except Exception:  # noqa: BLE001 — state lookup is best-effort
            pass
    return record


def _registry_name(hass: HomeAssistant, entry: Any) -> str | None:
    getter = getattr(entity_registry, "async_get_full_entity_name", None)
    if not callable(getter):
        return None
    try:
        return _opt(getter(hass, entry), _NAME_CAP)
    except Exception:  # noqa: BLE001 — name helper is a system boundary
        return None


def _entity_aliases(hass: HomeAssistant, entry: Any) -> list[str]:
    getter = getattr(entity_registry, "async_get_entity_aliases", None)
    if callable(getter):
        try:
            return _aliases(getter(hass, entry))
        except Exception:  # noqa: BLE001 — alias helper is a system boundary
            pass
    return _aliases(getattr(entry, "aliases", None))


def _device_area(hass: HomeAssistant, device_id: Any) -> str | None:
    seen: set[str] = set()
    while isinstance(device_id, str) and device_id and device_id not in seen:
        seen.add(device_id)
        try:
            device = device_registry.async_get(hass).async_get(device_id)
        except (AttributeError, TypeError, KeyError):
            return None
        if device is None:
            return None
        area = getattr(device, "area_id", None)
        if isinstance(area, str) and area:
            return area
        device_id = getattr(device, "via_device_id", None)
    return None


def _device(device: Any) -> dict[str, Any]:
    return {
        "id": _cap(getattr(device, "id", ""), _ID_CAP),
        "name": _opt(getattr(device, "name", None), _NAME_CAP),
        "name_by_user": _opt(getattr(device, "name_by_user", None), _NAME_CAP),
        "area_id": _opt(getattr(device, "area_id", None), _ID_CAP),
    }


def _area(area: Any) -> dict[str, Any]:
    return {
        "id": _cap(getattr(area, "id", None) or getattr(area, "area_id", ""), _ID_CAP),
        "name": _cap(getattr(area, "name", ""), _NAME_CAP),
        "aliases": _aliases(getattr(area, "aliases", None)),
        "floor_id": _opt(getattr(area, "floor_id", None), _ID_CAP),
    }


def _floor(floor: Any) -> dict[str, Any]:
    return {
        "floor_id": _cap(getattr(floor, "floor_id", None) or getattr(floor, "id", ""), _ID_CAP),
        "name": _cap(getattr(floor, "name", ""), _NAME_CAP),
        "aliases": _aliases(getattr(floor, "aliases", None)),
        "level": getattr(floor, "level", None),
    }


def _label(label: Any) -> dict[str, Any]:
    return {
        "label_id": _cap(getattr(label, "label_id", None) or getattr(label, "id", ""), _ID_CAP),
        "name": _cap(getattr(label, "name", ""), _NAME_CAP),
    }


def _aliases(values: Any) -> list[str]:
    if not values:
        return []
    # 2026.11 aliases mix strings with a computed-name sentinel. Stringifying that sentinel is not a name.
    strings = [value for value in list(values) if isinstance(value, str)]
    out: list[str] = []
    for value in strings[:_ALIAS_CAP]:
        text = _opt(value, _ALIAS_CHARS)
        if text:
            out.append(text)
    return out


def _cap(value: Any, maximum: int) -> str:
    text = str(value or "")
    return text[:maximum]


def _opt(value: Any, maximum: int) -> str | None:
    if value in (None, ""):
        return None
    return _cap(value, maximum)


def engine_url(entry: ConfigEntry) -> str:
    return str(entry.options.get(CONF_URL) or entry.data.get(CONF_URL) or DEFAULT_URL)
