#!/usr/bin/env python3
"""Home Assistant registry snapshot push."""

from __future__ import annotations

import importlib.util
import sys
import types
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = "klar_sync_test"


def _module(name: str) -> types.ModuleType:
    module = types.ModuleType(name)
    module.__path__ = []
    return module


def _load_sync() -> types.ModuleType:
    homeassistant = _module("homeassistant")
    components = _module("homeassistant.components")
    exposed = types.ModuleType("homeassistant.components.homeassistant.exposed_entities")
    exposed.async_should_expose = lambda _hass, _assistant, entity_id: entity_id == "light.living"
    ha_home = _module("homeassistant.components.homeassistant")
    config_entries = types.ModuleType("homeassistant.config_entries")
    config_entries.ConfigEntry = object
    core = types.ModuleType("homeassistant.core")
    core.HomeAssistant = object
    core.Event = object
    core.callback = lambda fn: fn
    helpers = _module("homeassistant.helpers")
    aiohttp_client = types.ModuleType("homeassistant.helpers.aiohttp_client")
    aiohttp_client.async_get_clientsession = lambda _hass: None
    event_helper = types.ModuleType("homeassistant.helpers.event")
    event_helper.async_track_state_change_event = lambda _hass, _entity_ids, _cb: (lambda: None)
    issue_registry = types.ModuleType("homeassistant.helpers.issue_registry")
    issue_registry.IssueSeverity = SimpleNamespace(WARNING="warning", ERROR="error")
    issue_registry.async_create_issue = lambda *args, **kwargs: None
    issue_registry.async_delete_issue = lambda *args, **kwargs: None
    area_registry = types.ModuleType("homeassistant.helpers.area_registry")
    device_registry = types.ModuleType("homeassistant.helpers.device_registry")
    entity_registry = types.ModuleType("homeassistant.helpers.entity_registry")
    floor_registry = types.ModuleType("homeassistant.helpers.floor_registry")
    label_registry = types.ModuleType("homeassistant.helpers.label_registry")
    aiohttp = types.ModuleType("aiohttp")
    aiohttp.ClientError = Exception
    aiohttp.ClientTimeout = lambda **_kwargs: None
    modules = {
        "aiohttp": aiohttp,
        "homeassistant": homeassistant,
        "homeassistant.components": components,
        "homeassistant.components.homeassistant": ha_home,
        "homeassistant.components.homeassistant.exposed_entities": exposed,
        "homeassistant.config_entries": config_entries,
        "homeassistant.core": core,
        "homeassistant.helpers": helpers,
        "homeassistant.helpers.aiohttp_client": aiohttp_client,
        "homeassistant.helpers.event": event_helper,
        "homeassistant.helpers.issue_registry": issue_registry,
        "homeassistant.helpers.area_registry": area_registry,
        "homeassistant.helpers.device_registry": device_registry,
        "homeassistant.helpers.entity_registry": entity_registry,
        "homeassistant.helpers.floor_registry": floor_registry,
        "homeassistant.helpers.label_registry": label_registry,
        PACKAGE: _module(PACKAGE),
        f"{PACKAGE}.languages": _load_languages(),
        f"{PACKAGE}.const": _load_const(),
    }
    asr_path = ROOT / "custom_components" / "klar_nlu" / "asr_boost.py"
    asr_spec = importlib.util.spec_from_file_location(f"{PACKAGE}.asr_boost", asr_path)
    if asr_spec is None or asr_spec.loader is None:
        raise RuntimeError(f"cannot load {asr_path}")
    asr_module = importlib.util.module_from_spec(asr_spec)
    addon_path = ROOT / "custom_components" / "klar_nlu" / "addon_host.py"
    addon_spec = importlib.util.spec_from_file_location(f"{PACKAGE}.addon_host", addon_path)
    if addon_spec is None or addon_spec.loader is None:
        raise RuntimeError(f"cannot load {addon_path}")
    addon_module = importlib.util.module_from_spec(addon_spec)
    path = ROOT / "custom_components" / "klar_nlu" / "sync.py"
    spec = importlib.util.spec_from_file_location(f"{PACKAGE}.sync", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    with patch.dict(sys.modules, modules):
        sys.modules[f"{PACKAGE}.asr_boost"] = asr_module
        sys.modules[f"{PACKAGE}.addon_host"] = addon_module
        asr_spec.loader.exec_module(asr_module)
        addon_spec.loader.exec_module(addon_module)
        spec.loader.exec_module(module)
    return module


def _load_languages() -> types.ModuleType:
    path = ROOT / "custom_components" / "klar_nlu" / "languages.py"
    spec = importlib.util.spec_from_file_location(f"{PACKAGE}.languages", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[f"{PACKAGE}.languages"] = module
    spec.loader.exec_module(module)
    return module


def _load_const() -> types.ModuleType:
    if PACKAGE not in sys.modules:
        sys.modules[PACKAGE] = _module(PACKAGE)
    if f"{PACKAGE}.languages" not in sys.modules:
        _load_languages()
    path = ROOT / "custom_components" / "klar_nlu" / "const.py"
    spec = importlib.util.spec_from_file_location(f"{PACKAGE}.const", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sync = _load_sync()


class _Map:
    def __init__(self, *items: object) -> None:
        self._items = {getattr(item, "id", getattr(item, "entity_id", getattr(item, "floor_id", ""))): item for item in items}

    def values(self) -> list[object]:
        return list(self._items.values())


class SyncTests(unittest.TestCase):
    def test_snapshot_includes_floors_aliases_and_assist(self) -> None:
        hass = SimpleNamespace()
        entry = SimpleNamespace(options={"assist_filter": True}, data={})
        entity = SimpleNamespace(
            entity_id="light.living",
            name="Living",
            original_name="Ceiling",
            has_entity_name=True,
            area_id="living",
            device_id="dev1",
            platform="hue",
            aliases=["decke"],
            labels=["Licht"],
            disabled_by=None,
        )
        device = SimpleNamespace(id="dev1", name="Hue", name_by_user=None, area_id="living")
        area = SimpleNamespace(id="living", name="Wohnzimmer", aliases=["wohnzimmer"], floor_id="upper")
        floor = SimpleNamespace(floor_id="upper", name="Upper Floor", aliases=["upstairs"], level=1)
        label = SimpleNamespace(label_id="lbl_1", name="Licht")
        sync.entity_registry.async_get = lambda _hass: SimpleNamespace(entities=_Map(entity))
        sync.device_registry.async_get = lambda _hass: SimpleNamespace(devices=_Map(device))
        sync.area_registry.async_get = lambda _hass: SimpleNamespace(areas=_Map(area))
        sync.floor_registry.async_get = lambda _hass: SimpleNamespace(floors=_Map(floor))
        sync.label_registry.async_get = lambda _hass: SimpleNamespace(labels=_Map(label))
        pusher = sync.HomeGraphSync(hass, entry, "http://127.0.0.1:10520", "token")
        snapshot = pusher.build_snapshot()
        self.assertEqual(snapshot["schema_version"], "1")
        self.assertEqual(snapshot["floors"][0]["floor_id"], "upper")
        self.assertEqual(snapshot["areas"][0]["floor_id"], "upper")
        self.assertEqual(snapshot["entities"][0]["aliases"], ["decke"])
        self.assertEqual(snapshot["labels"][0]["name"], "Licht")
        self.assertEqual(snapshot["assist"], ["light.living"])
        self.assertIn("registered_intents", snapshot)

    def test_hidden_entities_are_omitted_from_assist(self) -> None:
        hass = SimpleNamespace()
        entry = SimpleNamespace(options={"assist_filter": True}, data={})
        hidden = SimpleNamespace(
            entity_id="light.hidden",
            name="Hidden",
            original_name=None,
            has_entity_name=False,
            area_id=None,
            device_id=None,
            platform=None,
            aliases=[],
            labels=[],
            disabled_by=None,
        )
        sync.entity_registry.async_get = lambda _hass: SimpleNamespace(entities=_Map(hidden))
        sync.device_registry.async_get = lambda _hass: SimpleNamespace(devices=_Map())
        sync.area_registry.async_get = lambda _hass: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _hass: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _hass: SimpleNamespace(labels=_Map())
        snapshot = sync.HomeGraphSync(hass, entry, "http://127.0.0.1:10520", None).build_snapshot()
        self.assertEqual(snapshot["assist"], [])

    def test_snapshot_carries_the_device_class_where_one_is_set(self) -> None:
        def cover(entity_id: str, **classes: str | None) -> SimpleNamespace:
            return SimpleNamespace(
                entity_id=entity_id, name=entity_id, original_name=None, has_entity_name=False, area_id=None,
                device_id=None, platform=None, aliases=[], labels=[], disabled_by=None, **classes,
            )

        entities = [
            cover("cover.by_integration", device_class=None, original_device_class="garage"),
            cover("cover.by_user", device_class="gate", original_device_class="shutter"),
            cover("cover.unset", device_class=None, original_device_class=None),
            cover("cover.old_registry"),
        ]
        sync.entity_registry.async_get = lambda _hass: SimpleNamespace(entities=_Map(*entities))
        sync.device_registry.async_get = lambda _hass: SimpleNamespace(devices=_Map())
        sync.area_registry.async_get = lambda _hass: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _hass: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _hass: SimpleNamespace(labels=_Map())
        entry = SimpleNamespace(options={}, data={})
        snapshot = sync.HomeGraphSync(SimpleNamespace(), entry, "http://127.0.0.1:10520", None).build_snapshot()
        classes = {entity["entity_id"]: entity.get("device_class") for entity in snapshot["entities"]}
        self.assertEqual(classes["cover.by_integration"], "garage")
        self.assertEqual(classes["cover.by_user"], "gate")
        # No class, no key: the snapshot stays as it was for every other entity.
        self.assertNotIn("device_class", next(e for e in snapshot["entities"] if e["entity_id"] == "cover.unset"))
        self.assertNotIn("device_class", next(e for e in snapshot["entities"] if e["entity_id"] == "cover.old_registry"))

    def test_large_snapshot_filters_domains_then_caps(self) -> None:
        # R-10: sync keeps Assist + engine domains, then caps — sensors/automations drop out.
        count = 2216
        domains = ["light", "sensor", "automation", "button", "binary_sensor", "update", "person"]
        entities = [SimpleNamespace(
            entity_id=f"{domains[index % len(domains)]}.fixture_{index}", name=f"Fixture {index}",
            original_name="Original fixture name " * 4, has_entity_name=True, area_id=None,
            device_id=f"device_{index % 300}", platform="fixture",
            aliases=[f"fixture alias {index}", "alias " * 12], labels=["lighting"], disabled_by=None,
        ) for index in range(count)]
        devices = [SimpleNamespace(id=f"device_{index}", name=f"Device {index}", name_by_user=None,
            area_id=f"area_{index % 24}") for index in range(300)]
        areas = [SimpleNamespace(id=f"area_{index}", name=f"Area {index}", aliases=[],
            floor_id=f"floor_{index % 4}") for index in range(24)]
        floors = [SimpleNamespace(floor_id=f"floor_{index}", name=f"Floor {index}", aliases=[], level=index)
            for index in range(4)]
        label = SimpleNamespace(label_id="lighting", name="Lighting")
        sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(*entities))
        sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map(*devices))
        sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map(*areas))
        sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map(*floors))
        sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map(label))
        with patch.object(sync, "_exposed", side_effect=lambda _, entity_id: entity_id == entities[0].entity_id):
            snapshot = sync.HomeGraphSync(SimpleNamespace(), SimpleNamespace(options={"assist_filter": True}, data={}),
                "http://127.0.0.1:10520", None).build_snapshot()
        kept_ids = {row["entity_id"] for row in snapshot["entities"]}
        self.assertTrue(all(entity_id.startswith("light.") for entity_id in kept_ids))
        self.assertIn(entities[0].entity_id, kept_ids)
        self.assertNotIn("sensor.fixture_1", kept_ids)
        self.assertLessEqual(len(snapshot["entities"]), sync._ENTITY_CAP)
        self.assertEqual(snapshot["assist"], [entities[0].entity_id])
        self.assertEqual(len(snapshot["devices"]), 300)
        self.assertEqual(len(snapshot["areas"]), 24)
        self.assertEqual(len(snapshot["floors"]), 4)
        self.assertEqual(snapshot["labels"], [{"label_id": "lighting", "name": "Lighting"}])

    def test_home_assistant_2026_11_names_and_child_device_area(self) -> None:
        computed = object()
        entity = SimpleNamespace(
            entity_id="light.living",
            name="Living",
            original_name="Ceiling",
            compat_name="Hue Living",
            has_entity_name=True,
            area_id=None,
            device_id="dev1",
            platform="hue",
            aliases=[computed, "decke"],
            labels=[],
            disabled_by=None,
        )
        child = SimpleNamespace(id="dev1", name="Hue", name_by_user=None, area_id=None, via_device_id="strip")
        parent = SimpleNamespace(id="strip", name="Power strip", name_by_user=None, area_id="living", via_device_id=None)
        devices = {"dev1": child, "strip": parent}
        sync.entity_registry.async_get = lambda _hass: SimpleNamespace(entities=_Map(entity))
        sync.device_registry.async_get = lambda _hass: SimpleNamespace(
            async_get=lambda device_id: devices.get(device_id), devices=_Map(child, parent)
        )
        sync.area_registry.async_get = lambda _hass: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _hass: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _hass: SimpleNamespace(labels=_Map())
        entry = SimpleNamespace(options={"assist_filter": False}, data={})
        before = sync.HomeGraphSync(SimpleNamespace(), entry, "http://127.0.0.1:10520", None).build_snapshot()["entities"][0]
        self.assertEqual(before["name"], "Living")
        self.assertEqual(before["aliases"], ["decke"])
        self.assertEqual(before["area_id"], "living")
        sync.entity_registry.async_get_full_entity_name = lambda _hass, _entry: "Power strip Hue Living"
        sync.entity_registry.async_get_entity_aliases = lambda _hass, _entry: ["Power strip Hue Living", "decke"]
        try:
            row = sync.HomeGraphSync(SimpleNamespace(), entry, "http://127.0.0.1:10520", None).build_snapshot()["entities"][0]
        finally:
            del sync.entity_registry.async_get_full_entity_name
            del sync.entity_registry.async_get_entity_aliases
        self.assertEqual(row["name"], "Power strip Hue Living")
        self.assertEqual(row["aliases"], ["Power strip Hue Living", "decke", "Living", "Ceiling", "Hue Living"])
        self.assertEqual(row["area_id"], "living")

    def test_live_sync_retries_when_engine_is_gone(self) -> None:
        src = (ROOT / "custom_components" / "klar_nlu" / "sync.py").read_text(encoding="utf-8")
        self.assertIn("_PUSH_EVERY_S", src)
        self.assertIn("_RETRY_S", src)
        self.assertIn("async def _loop", src)
        self.assertIn("return False", src)
        self.assertIn("async_create_background_task", src)
        self.assertIn("self._loop()", src)

    def test_r10_alias_chars_and_entity_filter_match_engine(self) -> None:
        sync = _load_sync()
        self.assertEqual(sync._ALIAS_CHARS, 128)
        self.assertEqual(sync._ENTITY_CAP, 4096)
        self.assertIn("light", sync._KEEP_DOMAINS)
        long_alias = "y" * (sync._ALIAS_CHARS + 40)
        clipped = sync._aliases([long_alias, "ok"])
        self.assertEqual(len(clipped[0]), sync._ALIAS_CHARS)
        self.assertIn("ok", clipped)

    def test_r10_keeps_conversation_agent_when_capping(self) -> None:
        # Assist agents are not "exposed" and sit outside _KEEP_DOMAINS — still push them.
        lights = [
            SimpleNamespace(
                entity_id=f"light.lamp_{index}",
                name=f"Lamp {index}",
                original_name=None,
                has_entity_name=False,
                area_id=None,
                device_id=None,
                platform="test",
                aliases=[],
                labels=[],
                disabled_by=None,
            )
            for index in range(sync._ENTITY_CAP + 50)
        ]
        agent = SimpleNamespace(
            entity_id="conversation.klar_nlu",
            name="Klar",
            original_name=None,
            has_entity_name=False,
            area_id=None,
            device_id=None,
            platform="klar_nlu",
            aliases=[],
            labels=[],
            disabled_by=None,
        )
        sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(agent, *lights))
        sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
        sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())
        with patch.object(sync, "_exposed", return_value=False):
            snapshot = sync.HomeGraphSync(
                SimpleNamespace(),
                SimpleNamespace(options={"assist_filter": True}, data={}),
                "http://127.0.0.1:10520",
                None,
            ).build_snapshot()
        kept = {row["entity_id"] for row in snapshot["entities"]}
        self.assertIn("conversation.klar_nlu", kept)
        self.assertLessEqual(len(snapshot["entities"]), sync._ENTITY_CAP)

    def test_snapshot_includes_compact_live_state_and_attributes(self) -> None:
        states = {
            "climate.wohnzimmer": SimpleNamespace(
                state="heat",
                attributes={
                    "current_temperature": 21.5,
                    "temperature": 22.0,
                    "hvac_action": "heating",
                    "entity_picture": "/secret/ignored.png",
                    "nested": {"drop": True},
                },
            ),
        }
        hass = SimpleNamespace(
            states=SimpleNamespace(
                get=lambda eid: states.get(eid),
                async_all=lambda: [],
            )
        )
        entity = SimpleNamespace(
            entity_id="climate.wohnzimmer",
            name="Heizung Wohnzimmer",
            original_name=None,
            has_entity_name=True,
            area_id="living",
            device_id=None,
            platform="homematic",
            aliases=[],
            labels=[],
            disabled_by=None,
        )
        sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(entity))
        sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
        sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())
        snapshot = sync.HomeGraphSync(
            hass,
            SimpleNamespace(options={"assist_filter": True}, data={}),
            "http://127.0.0.1:10520",
            None,
        ).build_snapshot()
        row = snapshot["entities"][0]
        self.assertEqual(row["state"], "heat")
        self.assertEqual(row["attributes"]["current_temperature"], 21.5)
        self.assertEqual(row["attributes"]["temperature"], 22.0)
        self.assertEqual(row["attributes"]["hvac_action"], "heating")
        self.assertNotIn("entity_picture", row["attributes"])
        self.assertNotIn("nested", row["attributes"])

    def test_event_driven_hash_diff_skips_identical_pushes_and_filters_state_events(self) -> None:
        import asyncio

        current_state = {"val": "heat", "temp": 21.5}

        def get_state(eid: str) -> Any:
            if eid == "climate.wohnzimmer":
                return SimpleNamespace(state=current_state["val"], attributes={"current_temperature": current_state["temp"]})
            return None

        scheduled: list[float] = []

        class _Loop:
            def call_later(self, delay: float, _cb: Any) -> Any:
                scheduled.append(delay)
                return SimpleNamespace(cancel=lambda: None)

        hass = SimpleNamespace(
            states=SimpleNamespace(get=get_state, async_all=lambda: []),
            loop=_Loop(),
            config=SimpleNamespace(language="de"),
        )
        entity = SimpleNamespace(
            entity_id="climate.wohnzimmer", name="Heizung", original_name=None, has_entity_name=True,
            area_id="living", device_id=None, platform="homematic", aliases=[], labels=[], disabled_by=None,
        )
        sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(entity))
        sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
        sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())

        posts: list[dict[str, Any]] = []
        boost_calls: list[int] = []

        class _Resp:
            status = 200
            async def __aenter__(self) -> "_Resp":
                return self
            async def __aexit__(self, *args: Any) -> None:
                return None

        class _Session:
            def post(self, _url: str, data: bytes | None = None, json: dict[str, Any] | None = None, **_kw: Any) -> _Resp:
                if data is not None:
                    import json as _json

                    posts.append(_json.loads(data.decode("utf-8")))
                elif json is not None:
                    posts.append(json)
                return _Resp()

        async def _fake_refresh(_hass: Any) -> None:
            return None

        async def _fake_boost(*_args: Any, **_kw: Any) -> None:
            boost_calls.append(1)

        pusher = sync.HomeGraphSync(hass, SimpleNamespace(options={"assist_filter": False}, data={}), "http://127.0.0.1:10520", None)
        with (
            patch.object(sync, "async_get_clientsession", return_value=_Session()),
            patch.object(sync, "async_refresh_klar_hosts", side_effect=_fake_refresh),
            patch.object(sync, "export_asr_boost", side_effect=_fake_boost),
        ):
            # 1) Initial push sends snapshot and refreshes ASR boost
            self.assertTrue(asyncio.run(pusher.async_push()))
            self.assertEqual(len(posts), 1)
            self.assertEqual(len(boost_calls), 1)

            # 2) Identical snapshot is skipped via SHA-256 hash diff (0 extra HTTP POSTs)
            self.assertTrue(asyncio.run(pusher.async_push()))
            self.assertEqual(len(posts), 1)

            # 3) Live state change updates hash -> pushes once WITHOUT redoing ASR boost
            current_state["temp"] = 22.0
            self.assertTrue(asyncio.run(pusher.async_push()))
            self.assertEqual(len(posts), 2)
            self.assertEqual(len(boost_calls), 1)

        # 4) async_track_state_change_event subscribes ONLY to synced entity_ids and refreshes cleanly
        tracked: list[list[str]] = []
        unsubscribed: list[int] = []

        def fake_track(_hass: Any, entity_ids: list[str], _cb: Any) -> Any:
            tracked.append(list(entity_ids))
            return lambda: unsubscribed.append(1)

        with patch.object(sync, "async_track_state_change_event", side_effect=fake_track):
            pusher._started = True
            pusher._sync_state_tracker()
            self.assertEqual(tracked, [["climate.wohnzimmer"]])
            # Calling again with identical entity set is a no-op
            pusher._sync_state_tracker()
            self.assertEqual(len(tracked), 1)
            self.assertEqual(len(unsubscribed), 0)
            # Updating synced_ids unsubscribes old tracker and subscribes to new list
            pusher._synced_ids = {"climate.wohnzimmer", "light.decke"}
            pusher._sync_state_tracker()
            self.assertEqual(len(unsubscribed), 1)
            self.assertEqual(tracked[-1], ["climate.wohnzimmer", "light.decke"])

        # 5) _on_state_change ignores unchanged compact signatures and debounces real changes
        pusher._on_state_change(SimpleNamespace(data={
            "entity_id": "climate.wohnzimmer",
            "old_state": SimpleNamespace(state="heat", attributes={"current_temperature": 22.0, "ignored_attr": 1}),
            "new_state": SimpleNamespace(state="heat", attributes={"current_temperature": 22.0, "ignored_attr": 2}),
        }))
        self.assertEqual(scheduled, [])
        pusher._on_state_change(SimpleNamespace(data={
            "entity_id": "climate.wohnzimmer",
            "old_state": SimpleNamespace(state="heat", attributes={"current_temperature": 22.0}),
            "new_state": SimpleNamespace(state="off", attributes={"current_temperature": 22.0}),
        }))
        self.assertEqual(scheduled, [sync._STATE_DEBOUNCE_S])
        self.assertGreaterEqual(sync._PUSH_EVERY_S, 600.0)

    def test_issue_662_state_only_push_skips_registry_rebuild_and_uses_executor(self) -> None:
        import asyncio
        import json as _json

        current_state = {"val": "on", "brightness": 120}

        def get_state(eid: str) -> Any:
            if eid == "light.living":
                return SimpleNamespace(state=current_state["val"], attributes={"brightness": current_state["brightness"]})
            return None

        executor_calls: list[str] = []

        async def fake_executor(func: Any, *args: Any) -> Any:
            executor_calls.append(getattr(func, "__name__", str(func)))
            return func(*args)

        hass = SimpleNamespace(
            states=SimpleNamespace(get=get_state, async_all=lambda: []),
            async_add_executor_job=fake_executor,
            config=SimpleNamespace(language="en"),
        )
        light = SimpleNamespace(
            entity_id="light.living", name="Living", original_name=None, has_entity_name=True,
            area_id="living", device_id=None, platform="hue", aliases=[], labels=[], disabled_by=None,
        )
        sensor = SimpleNamespace(
            entity_id="sensor.noisy_power", name="Power", original_name=None, has_entity_name=True,
            area_id="living", device_id="dev_sensor", platform="shelly", aliases=[], labels=[], disabled_by=None,
        )
        er_calls = 0
        expose_calls = 0
        name_lookup_ids: list[str] = []

        def fake_er(_hass: Any) -> Any:
            nonlocal er_calls
            er_calls += 1
            return SimpleNamespace(entities=_Map(light, sensor))

        def fake_exposed(_hass: Any, entity_id: str) -> bool:
            nonlocal expose_calls
            expose_calls += 1
            return entity_id == "light.living"

        def fake_full_name(_hass: Any, entry: Any) -> str:
            name_lookup_ids.append(entry.entity_id)
            return str(entry.name)

        sync.entity_registry.async_get = fake_er
        sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
        sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
        sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
        sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())
        sync.entity_registry.async_get_full_entity_name = fake_full_name

        posts: list[dict[str, Any]] = []

        class _Resp:
            status = 200
            async def __aenter__(self) -> "_Resp":
                return self
            async def __aexit__(self, *args: Any) -> None:
                return None

        class _Session:
            def post(self, _url: str, data: bytes | None = None, **_kw: Any) -> _Resp:
                assert data is not None
                posts.append(_json.loads(data.decode("utf-8")))
                return _Resp()

        async def _noop(*_a: Any, **_kw: Any) -> None:
            return None

        pusher = sync.HomeGraphSync(hass, SimpleNamespace(options={"assist_filter": True}, data={}), "http://127.0.0.1:10520", None)
        try:
            with (
                patch.object(sync, "_exposed", side_effect=fake_exposed),
                patch.object(sync, "async_get_clientsession", return_value=_Session()),
                patch.object(sync, "async_refresh_klar_hosts", side_effect=_noop),
                patch.object(sync, "export_asr_boost", side_effect=_noop),
            ):
                # 1) Initial full build: unkept sensor must NOT trigger full-name lookup
                self.assertTrue(asyncio.run(pusher.async_push(force=True)))
                self.assertEqual(er_calls, 1)
                self.assertEqual(name_lookup_ids, ["light.living"])
                self.assertIn("_serialize_snapshot", executor_calls)
                self.assertIn("_structure_digest", executor_calls)

                # 2) State-only change: 0 registry reads, 0 expose checks, 0 structure_digest calls
                er_before = er_calls
                expose_before = expose_calls
                executor_calls.clear()
                current_state["brightness"] = 200
                pusher._dirty_state_ids.add("light.living")
                self.assertTrue(asyncio.run(pusher.async_push()))
                self.assertEqual(er_calls, er_before)
                self.assertEqual(expose_calls, expose_before)
                self.assertEqual(executor_calls, ["_serialize_snapshot"])
                self.assertEqual(posts[-1]["entities"][0]["attributes"]["brightness"], 200)
        finally:
            del sync.entity_registry.async_get_full_entity_name

    def test_issue_662_async_stop_cancels_inflight_push_and_blocks_further_posts(self) -> None:
        import asyncio

        async def _run() -> None:
            loop = asyncio.get_running_loop()
            entered = asyncio.Event()
            release = asyncio.Event()
            post_attempts = 0

            class _SlowSession:
                def post(self, _url: str, **_kw: Any) -> Any:
                    nonlocal post_attempts
                    post_attempts += 1

                    class _Ctx:
                        async def __aenter__(self) -> Any:
                            entered.set()
                            await release.wait()
                            return SimpleNamespace(status=200)

                        async def __aexit__(self, *args: Any) -> None:
                            return None

                    return _Ctx()

            async def _noop(*_a: Any, **_kw: Any) -> None:
                return None

            hass = SimpleNamespace(
                loop=loop,
                bus=SimpleNamespace(async_listen=lambda _ev, _cb: (lambda: None)),
                states=SimpleNamespace(get=lambda _eid: None, async_all=lambda: []),
                async_create_task=loop.create_task,
                config=SimpleNamespace(language="en"),
            )
            light = SimpleNamespace(
                entity_id="light.living", name="Living", original_name=None, has_entity_name=True,
                area_id=None, device_id=None, platform="hue", aliases=[], labels=[], disabled_by=None,
            )
            sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(light))
            sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
            sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
            sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
            sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())

            pusher = sync.HomeGraphSync(hass, SimpleNamespace(options={"assist_filter": False}, data={}), "http://127.0.0.1:10520", None)
            pusher._started = True

            with (
                patch.object(sync, "async_get_clientsession", return_value=_SlowSession()),
                patch.object(sync, "async_refresh_klar_hosts", side_effect=_noop),
                patch.object(sync, "export_asr_boost", side_effect=_noop),
            ):
                pusher._schedule()
                await asyncio.wait_for(entered.wait(), timeout=2.0)
                self.assertEqual(post_attempts, 1)
                self.assertIsNotNone(pusher._push_task)

                # Unloading/disabling must cancel the in-flight push immediately.
                await asyncio.wait_for(pusher.async_stop(), timeout=2.0)
                self.assertIsNone(pusher._push_task)
                self.assertTrue(pusher._stopped)

                # Subsequent push or state/registry events after stop are no-ops.
                self.assertFalse(await pusher.async_push(force=True))
                pusher._on_change(SimpleNamespace())
                self.assertIsNone(pusher._debounce)
                self.assertEqual(post_attempts, 1)

        asyncio.run(_run())

    def test_configurable_sync_interval_and_incremental_state_patch(self) -> None:
        import asyncio

        async def _run() -> None:
            loop = asyncio.get_running_loop()
            scheduled: list[float] = []
            patched_bodies: list[dict] = []
            posted_urls: list[str] = []
            patch_status = 200

            class _Resp:
                def __init__(self, status: int) -> None:
                    self.status = status
                async def __aenter__(self):
                    return self
                async def __aexit__(self, *_a):
                    return False

            class _Sess:
                def post(self, url, **_kw):
                    posted_urls.append(url)
                    return _Resp(200)
                def patch(self, _url, **kw):
                    patched_bodies.append(kw.get("json") or {})
                    return _Resp(patch_status)

            async def _noop(*_a, **_kw):
                return None

            live_state = SimpleNamespace(state="off", attributes={"brightness": 100})
            entry = SimpleNamespace(entry_id="e1", options={"assist_filter": False}, data={})
            hass = SimpleNamespace(
                loop=SimpleNamespace(call_later=lambda delay, cb: (scheduled.append(delay), SimpleNamespace(cancel=lambda: None))[1]),
                bus=SimpleNamespace(async_listen=lambda _ev, _cb: (lambda: None)),
                states=SimpleNamespace(get=lambda eid: live_state if eid == "light.living" else None, async_all=lambda: []),
                data={sync.DOMAIN: {"e1": {"engine_settings": {"home_sync_interval_secs": 300}}}},
                async_create_task=loop.create_task,
                config=SimpleNamespace(language="en"),
            )
            light = SimpleNamespace(
                entity_id="light.living", name="Living", original_name=None, has_entity_name=True,
                area_id=None, device_id=None, platform="hue", aliases=[], labels=[], disabled_by=None,
            )
            sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(light))
            sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
            sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
            sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
            sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())

            pusher = sync.HomeGraphSync(hass, entry, "http://127.0.0.1:10520", None)
            pusher._started = True

            with (
                patch.object(sync, "async_get_clientsession", return_value=_Sess()),
                patch.object(sync, "async_refresh_klar_hosts", side_effect=_noop),
                patch.object(sync, "export_asr_boost", side_effect=_noop),
            ):
                # 1. Initial full push sends POST /api/v2/home.
                self.assertTrue(await pusher.async_push(force=True))
                self.assertEqual(len(posted_urls), 1)

                # 2. State change honors configured 300s interval and sends incremental PATCH only.
                live_state = SimpleNamespace(state="on", attributes={"brightness": 220})
                pusher._on_state_change(SimpleNamespace(data={
                    "entity_id": "light.living",
                    "old_state": SimpleNamespace(state="off", attributes={"brightness": 100}),
                    "new_state": live_state,
                }))
                self.assertEqual(scheduled, [300.0])
                self.assertTrue(await pusher.async_push())
                self.assertEqual(len(posted_urls), 1)
                self.assertEqual(patched_bodies, [{"updates": [{"entity_id": "light.living", "state": "on", "attributes": {"brightness": 220}}]}])

                # 3. On 409 Conflict (engine restarted without full snapshot), falls back to full POST.
                patch_status = 409
                live_state = SimpleNamespace(state="off", attributes={})
                pusher._dirty_state_ids.add("light.living")
                self.assertTrue(await pusher.async_push())
                self.assertEqual(len(posted_urls), 2)

                # 4. home_sync_interval_secs = 0 disables live-state debounce pushes.
                hass.data[sync.DOMAIN]["e1"]["engine_settings"]["home_sync_interval_secs"] = 0
                scheduled.clear()
                pusher._on_state_change(SimpleNamespace(data={
                    "entity_id": "light.living",
                    "old_state": SimpleNamespace(state="off", attributes={}),
                    "new_state": SimpleNamespace(state="on", attributes={}),
                }))
                self.assertEqual(scheduled, [])

        asyncio.run(_run())

    def test_exposed_only_state_tracking_non_starving_throttle_and_gzip_push(self) -> None:
        import asyncio
        import gzip
        import json as _json

        async def _run() -> None:
            loop = asyncio.get_running_loop()
            now_clock = [100.0]
            scheduled: list[float] = []
            cancels = 0
            posts: list[tuple[dict, bytes]] = []
            post_statuses = [415, 200, 200]

            class _Handle:
                def cancel(self) -> None:
                    nonlocal cancels
                    cancels += 1

            def fake_call_later(delay: float, _cb: Any) -> _Handle:
                scheduled.append(delay)
                return _Handle()

            class _Resp:
                def __init__(self, status: int) -> None:
                    self.status = status
                async def __aenter__(self):
                    return self
                async def __aexit__(self, *_a):
                    return False

            class _Sess:
                def post(self, _url: str, data: bytes = b"", headers: dict | None = None, **_kw: Any):
                    posts.append((dict(headers or {}), data))
                    return _Resp(post_statuses.pop(0) if post_statuses else 200)

            async def _noop(*_a: Any, **_kw: Any):
                return None

            entry = SimpleNamespace(entry_id="e2", options={"assist_filter": True}, data={})
            hass = SimpleNamespace(
                loop=SimpleNamespace(call_later=fake_call_later, time=lambda: now_clock[0]),
                bus=SimpleNamespace(async_listen=lambda _ev, _cb: (lambda: None)),
                states=SimpleNamespace(get=lambda _eid: SimpleNamespace(state="on", attributes={}), async_all=lambda: []),
                data={sync.DOMAIN: {"e2": {"engine_settings": {"home_sync_interval_secs": 60}}}},
                async_create_task=loop.create_task,
                config=SimpleNamespace(language="en"),
            )
            # 120 entities so full JSON > 16 KiB (triggers gzip compression); only light.exposed is Assist-exposed.
            rows = [
                SimpleNamespace(
                    entity_id="light.exposed", name="Exposed Lamp", original_name=None, has_entity_name=True,
                    area_id=None, device_id=None, platform="hue", aliases=["desk lamp"], labels=[], disabled_by=None,
                ),
                *[
                    SimpleNamespace(
                        entity_id=f"light.hidden_{i:03d}", name=f"Hidden Fixture {i:03d} Long Label",
                        original_name=None, has_entity_name=True, area_id=None, device_id=None,
                        platform="hue", aliases=[f"hidden alias {i:03d}"], labels=[], disabled_by=None,
                    )
                    for i in range(120)
                ],
            ]
            sync.entity_registry.async_get = lambda _: SimpleNamespace(entities=_Map(*rows))
            sync.device_registry.async_get = lambda _: SimpleNamespace(devices=_Map())
            sync.area_registry.async_get = lambda _: SimpleNamespace(areas=_Map())
            sync.floor_registry.async_get = lambda _: SimpleNamespace(floors=_Map())
            sync.label_registry.async_get = lambda _: SimpleNamespace(labels=_Map())

            pusher = sync.HomeGraphSync(hass, entry, "http://127.0.0.1:10520", None)
            pusher._started = True

            with (
                patch.object(sync, "_exposed", side_effect=lambda _h, eid: eid == "light.exposed"),
                patch.object(sync, "async_get_clientsession", return_value=_Sess()),
                patch.object(sync, "async_refresh_klar_hosts", side_effect=_noop),
                patch.object(sync, "export_asr_boost", side_effect=_noop),
            ):
                # 1) Full push compresses >16KiB snapshot with gzip and falls back to plain JSON on 415.
                self.assertTrue(await pusher.async_push(force=True))
                self.assertEqual(len(posts), 2)
                self.assertEqual(posts[0][0].get("Content-Encoding"), "gzip")
                decompressed = _json.loads(gzip.decompress(posts[0][1]).decode("utf-8"))
                self.assertEqual(len(decompressed["entities"]), 121)
                self.assertNotIn("Content-Encoding", posts[1][0])

                # 2) Exposed-only state tracking when assist_filter=True.
                self.assertEqual(pusher._synced_ids, {"light.exposed"})

                # 3) Non-starving throttle: repeated state changes do NOT reset/cancel the 60s window.
                ev = SimpleNamespace(data={
                    "entity_id": "light.exposed",
                    "old_state": SimpleNamespace(state="off", attributes={}),
                    "new_state": SimpleNamespace(state="on", attributes={}),
                })
                pusher._on_state_change(ev)
                self.assertEqual(scheduled, [60.0])
                self.assertEqual(cancels, 0)
                now_clock[0] = 120.0
                pusher._on_state_change(ev)
                self.assertEqual(scheduled, [60.0])
                self.assertEqual(cancels, 0)

                # 4) Structural registry change DOES shorten the active 60s state timer to 0.6s.
                pusher._on_change(SimpleNamespace())
                self.assertEqual(cancels, 1)
                self.assertEqual(scheduled, [60.0, sync._DEBOUNCE_S])

        asyncio.run(_run())


if __name__ == "__main__":
    unittest.main()
