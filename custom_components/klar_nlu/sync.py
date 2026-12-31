"""Push live Home Assistant registries to the Klar engine."""

from __future__ import annotations

import asyncio
import gzip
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

from .addon_host import async_refresh_klar_hosts
from .asr_boost import export_asr_boost
from .const import (
    CONF_ASSIST_FILTER,
    CONF_URL,
    DEFAULT_ASSIST_FILTER,
    DEFAULT_URL,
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
_STATE_DEBOUNCE_S = 60.0
_MIN_STATE_INTERVAL_S = 5.0
_MAX_STATE_INTERVAL_S = 3600.0
_INCREMENTAL_BATCH_CAP = 256
_GZIP_MIN_BYTES = 16 * 1024
_PUSH_EVERY_S = 1800.0  # rare safety reconcile; steady state is event-driven + incremental state patches
_RETRY_S = 15.0
_YIELD_BATCH = 200  # yield to HA event loop during large registry scans (issue #662)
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
        self._stopped = False
        self._debounce: asyncio.TimerHandle | None = None
        self._debounce_deadline: float | None = None
        self._tick: asyncio.Task[None] | None = None
        self._push_task: asyncio.Task[bool] | None = None
        self._reschedule_delay: float | None = None
        self._push_lock = asyncio.Lock()
        self._last_digest: str | None = None
        self._last_structure_digest: str | None = None
        self._cached_snapshot: dict[str, Any] | None = None
        self._entity_index: dict[str, dict[str, Any]] = {}
        self._structure_dirty = True
        self._dirty_state_ids: set[str] = set()
        self._synced_ids: set[str] = set()
        self._last_ok = True

    async def async_start(self) -> None:
        self._stopped = False
        self._started = True
        self._structure_dirty = True
        self._last_ok = await self.async_push(force=True)
        if self._stopped:
            return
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
        self._stopped = True
        self._reschedule_delay = None
        if self._debounce is not None:
            self._debounce.cancel()
            self._debounce = None
        self._debounce_deadline = None
        if self._state_unsub is not None:
            self._state_unsub()
            self._state_unsub = None
        self._tracked_ids = frozenset()
        while self._unsubs:
            self._unsubs.pop()()
        for task_attr in ("_tick", "_push_task"):
            task = getattr(self, task_attr)
            setattr(self, task_attr, None)
            if task is not None and not task.done():
                task.cancel()
                try:
                    await task
                except asyncio.CancelledError:
                    pass

    def _sync_state_tracker(self) -> None:
        if not self._started or self._stopped:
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
        while not self._stopped:
            await asyncio.sleep(delay)
            if self._stopped:
                return
            # Periodic reconcile refreshes full registry structure in case an event was missed.
            self._structure_dirty = True
            ok = await self.async_push(force=not self._last_ok)
            self._last_ok = ok
            delay = _PUSH_EVERY_S if ok else _RETRY_S

    @callback
    def _on_change(self, _event: Event) -> None:
        if self._stopped:
            return
        self._structure_dirty = True
        self._arm_debounce(_DEBOUNCE_S)

    def _state_sync_interval_s(self) -> float:
        """Read configurable live-state sync interval from cached engine settings."""
        stored = (self.hass.data.get(DOMAIN) or {}).get(self._entry.entry_id) if getattr(self.hass, "data", None) else None
        raw = (stored.get("engine_settings") or {}).get("home_sync_interval_secs") if isinstance(stored, dict) else None
        if isinstance(raw, bool) or not isinstance(raw, (int, float)):
            return _STATE_DEBOUNCE_S
        val = float(raw)
        if val <= 0:
            return 0.0
        return max(_MIN_STATE_INTERVAL_S, min(_MAX_STATE_INTERVAL_S, val))

    @callback
    def _on_state_change(self, event: Event) -> None:
        if self._stopped:
            return
        interval_s = self._state_sync_interval_s()
        if interval_s <= 0:
            return
        data = getattr(event, "data", None)
        if not isinstance(data, dict):
            return
        if _state_signature(data.get("old_state")) == _state_signature(data.get("new_state")):
            return
        entity_id = data.get("entity_id")
        if isinstance(entity_id, str) and entity_id:
            self._dirty_state_ids.add(entity_id)
        self._arm_debounce(interval_s, throttle=True)

    def _arm_debounce(self, delay_s: float, *, throttle: bool = False) -> None:
        if self._stopped:
            return
        if self._push_task is not None and not self._push_task.done():
            # Coalesce into a single follow-up push once the active push finishes.
            if self._reschedule_delay is None or delay_s < self._reschedule_delay:
                self._reschedule_delay = delay_s
            return
        now = self.hass.loop.time() if callable(getattr(self.hass.loop, "time", None)) else 0.0
        target = now + delay_s
        if throttle and self._debounce is not None:
            # Non-starving throttle window: keep an existing timer if it fires sooner or equal.
            if self._debounce_deadline is None or self._debounce_deadline <= target:
                return
        if self._debounce is not None:
            self._debounce.cancel()
        self._debounce_deadline = target
        self._debounce = self.hass.loop.call_later(delay_s, self._schedule)

    def _schedule(self) -> None:
        self._debounce = None
        self._debounce_deadline = None
        if self._stopped:
            return
        if self._push_task is not None and not self._push_task.done():
            self._reschedule_delay = min(self._reschedule_delay or _STATE_DEBOUNCE_S, _DEBOUNCE_S)
            return
        self._push_task = self.hass.async_create_task(self._run_scheduled_push())

    async def _run_scheduled_push(self) -> bool:
        try:
            return await self.async_push()
        finally:
            self._push_task = None
            delay = self._reschedule_delay
            self._reschedule_delay = None
            if delay is not None and not self._stopped:
                self._arm_debounce(delay)

    async def _run_in_executor(self, func: Any, *args: Any) -> Any:
        executor = getattr(self.hass, "async_add_executor_job", None)
        if callable(executor):
            return await executor(func, *args)
        return func(*args)

    async def async_push(self, *, force: bool = False) -> bool:
        if self._stopped:
            return False
        async with self._push_lock:
            if self._stopped:
                return False
            rebuild_structure = force or self._structure_dirty or self._cached_snapshot is None
            if rebuild_structure:
                self._structure_dirty = False
                self._dirty_state_ids.clear()
                snapshot = await self._async_build_snapshot()
                if self._stopped:
                    return False
                self._cached_snapshot = snapshot
                self._entity_index = {row["entity_id"]: row for row in snapshot["entities"]}
                assist_filter = bool(self._entry.options.get(CONF_ASSIST_FILTER, DEFAULT_ASSIST_FILTER))
                self._synced_ids = set(snapshot.get("assist") or []) if assist_filter else set(self._entity_index)
                self._sync_state_tracker()
            else:
                snapshot = self._cached_snapshot
                assert snapshot is not None
                dirty_ids = set(self._dirty_state_ids)
                self._dirty_state_ids.clear()
                if dirty_ids and len(dirty_ids) <= _INCREMENTAL_BATCH_CAP:
                    patched = await self._async_push_state_patch(snapshot, dirty_ids)
                    if patched is True:
                        return True
                    if patched is False:
                        return False
                    # patched is None -> engine needs full snapshot (404/405/409); fall through.
                await self._async_patch_live_states(snapshot, dirty_ids)
                if self._stopped:
                    return False

            payload_bytes, digest = await self._run_in_executor(_serialize_snapshot, snapshot)
            if self._stopped:
                return False
            if not force and digest == self._last_digest:
                return True

            gzip_bytes = (
                await self._run_in_executor(gzip.compress, payload_bytes, 6)
                if len(payload_bytes) >= _GZIP_MIN_BYTES
                else None
            )
            if self._stopped:
                return False
            await async_refresh_klar_hosts(self.hass)
            if self._stopped:
                return False
            session = async_get_clientsession(self.hass)
            base_headers = {**engine_headers(self._token), "Content-Type": "application/json"}
            last_err: Exception | None = None
            for base in engine_url_candidates(self._url):
                if self._stopped:
                    return False
                attempts = (
                    [(gzip_bytes, {**base_headers, "Content-Encoding": "gzip"}), (payload_bytes, base_headers)]
                    if gzip_bytes is not None
                    else [(payload_bytes, base_headers)]
                )
                for wire_bytes, headers in attempts:
                    try:
                        async with session.post(
                            f"{base}/api/v2/home",
                            data=wire_bytes,
                            headers=headers,
                            timeout=ClientTimeout(total=8),
                        ) as resp:
                            if resp.status == 415 and headers.get("Content-Encoding") == "gzip":
                                continue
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
                            if rebuild_structure:
                                struct_digest = await self._run_in_executor(_structure_digest, snapshot)
                                if not self._stopped and struct_digest != self._last_structure_digest:
                                    self._last_structure_digest = struct_digest
                                    await self._refresh_asr_boost()
                            return True
                    except (ClientError, TimeoutError, OSError) as err:
                        last_err = err
                        break
            if last_err is not None:
                _LOGGER.debug("Klar home snapshot not pushed: %s", last_err)
            self._last_ok = False
            return False

    async def _async_push_state_patch(self, snapshot: dict[str, Any], dirty_ids: set[str]) -> bool | None:
        """Send only changed entity states via PATCH /api/v2/home/states.

        Returns True on success, False on transient error, or None to fall back to a full snapshot.
        """
        states = getattr(self.hass, "states", None)
        getter = getattr(states, "get", None) if states is not None else None
        if not callable(getter):
            return None
        updates: list[dict[str, Any]] = []
        for eid in sorted(dirty_ids):
            row = self._entity_index.get(eid)
            if row is None:
                continue
            try:
                _replace_live_state(row, getter(eid))
            except Exception as err:  # noqa: BLE001 — state lookup is best-effort
                _LOGGER.debug("Klar state patch skipped for %s: %s", eid, err)
                continue
            entry_patch: dict[str, Any] = {"entity_id": eid}
            if "state" in row:
                entry_patch["state"] = row["state"]
            if "attributes" in row:
                entry_patch["attributes"] = row["attributes"]
            updates.append(entry_patch)
        if not updates:
            return True
        await async_refresh_klar_hosts(self.hass)
        if self._stopped:
            return False
        session = async_get_clientsession(self.hass)
        patch_fn = getattr(session, "patch", None)
        if not callable(patch_fn):
            return None
        headers = {**engine_headers(self._token), "Content-Type": "application/json"}
        body = {"updates": updates}
        for base in engine_url_candidates(self._url):
            if self._stopped:
                return False
            try:
                async with patch_fn(
                    f"{base}/api/v2/home/states",
                    json=body,
                    headers=headers,
                    timeout=ClientTimeout(total=5),
                ) as resp:
                    if resp.status in (404, 405, 409):
                        return None
                    if resp.status >= 400:
                        self._last_ok = False
                        return False
                    self._last_ok = True
                    return True
            except (ClientError, TimeoutError, OSError) as err:
                _LOGGER.debug("Klar state patch failed on %s: %s", base, err)
                continue
        self._last_ok = False
        return False

    async def _async_patch_live_states(self, snapshot: dict[str, Any], dirty_ids: set[str]) -> None:
        """Update live state/attributes on cached entity rows without rescanning registries."""
        states = getattr(self.hass, "states", None)
        getter = getattr(states, "get", None) if states is not None else None
        if not callable(getter):
            return
        if dirty_ids:
            targets = [self._entity_index[eid] for eid in dirty_ids if eid in self._entity_index]
        else:
            targets = snapshot["entities"]
        for idx, row in enumerate(targets):
            if idx > 0 and idx % _YIELD_BATCH == 0:
                await asyncio.sleep(0)
                if self._stopped:
                    return
            try:
                _replace_live_state(row, getter(row["entity_id"]))
            except Exception:  # noqa: BLE001 — state lookup is best-effort
                pass

    async def _refresh_asr_boost(self) -> None:
        """Keep wyoming --initial-prompt file in sync after graph changes."""
        language = str(getattr(self.hass.config, "language", None) or "").strip() or None
        try:
            await export_asr_boost(self.hass, self._entry, language=language)
        except Exception as err:  # noqa: BLE001 — boost export must not break home sync
            _LOGGER.debug("Klar asr_boost refresh skipped: %s", err)

    def _snapshot_registries(self) -> tuple[Any, Any, Any, Any, Any, bool, list[Any]]:
        er = entity_registry.async_get(self.hass)
        return (
            er,
            device_registry.async_get(self.hass),
            area_registry.async_get(self.hass),
            floor_registry.async_get(self.hass),
            label_registry.async_get(self.hass),
            bool(self._entry.options.get(CONF_ASSIST_FILTER, DEFAULT_ASSIST_FILTER)),
            list(er.entities.values()),
        )

    async def _async_build_snapshot(self) -> dict[str, Any]:
        """Build a full home-graph snapshot, pre-filtering domains and yielding cooperatively."""
        _er, dr, ar, fr, lr, assist_filter, raw_entries = self._snapshot_registries()
        assist_ids: set[str] = set()
        if assist_filter:
            for idx, entry in enumerate(raw_entries):
                if idx > 0 and idx % _YIELD_BATCH == 0:
                    await asyncio.sleep(0)
                    if self._stopped:
                        return _empty_snapshot()
                if not getattr(entry, "disabled_by", None) and _exposed(self.hass, entry.entity_id):
                    assist_ids.add(entry.entity_id)

        kept: list[dict[str, Any]] = []
        known: set[str] = set()
        for idx, entry in enumerate(raw_entries):
            if idx > 0 and idx % _YIELD_BATCH == 0:
                await asyncio.sleep(0)
                if self._stopped:
                    return _empty_snapshot()
            row = self._kept_registry_row(entry, assist_ids, dr)
            if row is not None:
                known.add(row["entity_id"])
                kept.append(row)

        states = getattr(self.hass, "states", None)
        async_all = getattr(states, "async_all", None) if states is not None else None
        if callable(async_all):
            for idx, state in enumerate(async_all()):
                if idx > 0 and idx % _YIELD_BATCH == 0:
                    await asyncio.sleep(0)
                    if self._stopped:
                        return _empty_snapshot()
                entity_id = str(getattr(state, "entity_id", "") or "")
                if entity_id and entity_id not in known and _keep_synced_entity(entity_id, assist_ids):
                    kept.append(_state_entity(state))
                    known.add(entity_id)

        return _finalize_snapshot(self.hass, kept, assist_ids, assist_filter, dr, ar, fr, lr)

    def _kept_registry_row(self, entry: Any, assist_ids: set[str], dr: Any) -> dict[str, Any] | None:
        if getattr(entry, "disabled_by", None):
            return None
        eid = getattr(entry, "entity_id", "")
        if not eid or not _keep_synced_entity(eid, assist_ids):
            return None
        return _entity(self.hass, entry, dr)

    def build_snapshot(self) -> dict[str, Any]:
        """Synchronous snapshot builder kept for direct callers and unit tests."""
        _er, dr, ar, fr, lr, assist_filter, raw_entries = self._snapshot_registries()
        assist_ids = (
            {entry.entity_id for entry in raw_entries if not getattr(entry, "disabled_by", None) and _exposed(self.hass, entry.entity_id)}
            if assist_filter
            else set()
        )
        kept: list[dict[str, Any]] = []
        known: set[str] = set()
        for entry in raw_entries:
            row = self._kept_registry_row(entry, assist_ids, dr)
            if row is not None:
                known.add(row["entity_id"])
                kept.append(row)
        states = getattr(self.hass, "states", None)
        async_all = getattr(states, "async_all", None) if states is not None else None
        if callable(async_all):
            for state in async_all():
                entity_id = str(getattr(state, "entity_id", "") or "")
                if entity_id and entity_id not in known and _keep_synced_entity(entity_id, assist_ids):
                    kept.append(_state_entity(state))
                    known.add(entity_id)
        return _finalize_snapshot(self.hass, kept, assist_ids, assist_filter, dr, ar, fr, lr)


def _empty_snapshot() -> dict[str, Any]:
    return {
        "schema_version": _HOME_SCHEMA,
        "entities": [],
        "devices": [],
        "areas": [],
        "floors": [],
        "labels": [],
        "assist": [],
        "registered_intents": [],
    }


def _finalize_snapshot(
    hass: HomeAssistant,
    filtered: list[dict[str, Any]],
    assist_ids: set[str],
    assist_filter: bool,
    dr: Any,
    ar: Any,
    fr: Any,
    lr: Any,
) -> dict[str, Any]:
    # R-10: cap after Assist inclusion so conversation.* / exposed Assist rows are never dropped.
    priority = [row for row in filtered if _assist_priority(row["entity_id"], assist_ids)]
    others = [row for row in filtered if not _assist_priority(row["entity_id"], assist_ids)]
    keep_priority = priority[:_ENTITY_CAP]
    entities = keep_priority + others[: max(0, _ENTITY_CAP - len(keep_priority))]
    # D-15: engine treats a missing assist list as empty (nothing exposed).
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
        "registered_intents": _registered_intents(hass),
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


def _serialize_snapshot(snapshot: dict[str, Any]) -> tuple[bytes, str]:
    raw = json.dumps(snapshot, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return raw, hashlib.sha256(raw).hexdigest()


def _snapshot_digest(snapshot: dict[str, Any]) -> str:
    return _serialize_snapshot(snapshot)[1]


def _structure_digest(snapshot: dict[str, Any]) -> str:
    stripped = {
        **snapshot,
        "entities": [
            {k: v for k, v in row.items() if k not in ("state", "attributes")}
            for row in snapshot.get("entities", [])
        ],
    }
    return _snapshot_digest(stripped)


def _replace_live_state(record: dict[str, Any], state_obj: Any) -> None:
    record.pop("state", None)
    record.pop("attributes", None)
    _attach_live_state(record, state_obj)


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


def _entity(hass: HomeAssistant, entry: Any, dr: Any = None) -> dict[str, Any]:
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
    area = _opt(getattr(entry, "area_id", None), _ID_CAP) or _opt(_device_area(hass, getattr(entry, "device_id", None), dr), _ID_CAP)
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


def _device_area(hass: HomeAssistant, device_id: Any, dr: Any = None) -> str | None:
    if not isinstance(device_id, str) or not device_id:
        return None
    reg = dr if dr is not None else device_registry.async_get(hass)
    seen: set[str] = set()
    while isinstance(device_id, str) and device_id and device_id not in seen:
        seen.add(device_id)
        try:
            device = reg.async_get(device_id)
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
