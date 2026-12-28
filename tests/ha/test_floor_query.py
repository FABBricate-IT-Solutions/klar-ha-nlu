#!/usr/bin/env python3
"""Floor GetState expands to one spoken room status per area."""

from __future__ import annotations

import importlib.util
import sys
import types
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = "klar_floor_query_test"


def _module(name: str) -> types.ModuleType:
    module = types.ModuleType(name)
    module.__path__ = []
    return module


def _load(name: str, rel: str) -> types.ModuleType:
    path = ROOT / "custom_components" / "klar_nlu" / rel
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def _load_floor_query() -> types.ModuleType:
    homeassistant = _module("homeassistant")
    core = types.ModuleType("homeassistant.core")
    core.HomeAssistant = object
    helpers = _module("homeassistant.helpers")
    area_registry = types.ModuleType("homeassistant.helpers.area_registry")
    area_registry.async_get = Mock()
    entity_registry = types.ModuleType("homeassistant.helpers.entity_registry")
    entity_registry.async_get = Mock()
    floor_registry = types.ModuleType("homeassistant.helpers.floor_registry")
    floor_registry.async_get = Mock()
    device_registry = types.ModuleType("homeassistant.helpers.device_registry")
    device_registry.async_get = Mock()
    helpers.area_registry = area_registry
    helpers.entity_registry = entity_registry
    helpers.floor_registry = floor_registry
    helpers.device_registry = device_registry
    package = _module(PACKAGE)
    sys.modules.update(
        {
            "homeassistant": homeassistant,
            "homeassistant.core": core,
            "homeassistant.helpers": helpers,
            "homeassistant.helpers.area_registry": area_registry,
            "homeassistant.helpers.entity_registry": entity_registry,
            "homeassistant.helpers.floor_registry": floor_registry,
            "homeassistant.helpers.device_registry": device_registry,
            PACKAGE: package,
        }
    )
    _load(f"{PACKAGE}.clock_speech", "clock_speech.py")
    _load(f"{PACKAGE}.speech_locale", "speech_locale.py")
    _load(f"{PACKAGE}.speech", "speech.py")
    _load(f"{PACKAGE}.intents", "intents.py")
    return _load(f"{PACKAGE}.floor_query", "floor_query.py")


floor_query = _load_floor_query()


class _State:
    def __init__(self, entity_id: str, state: str, name: str, **attrs: object) -> None:
        self.entity_id = entity_id
        self.state = state
        self.name = name
        self.attributes = {"friendly_name": name, **attrs}


class _States:
    def __init__(self, *states: _State) -> None:
        self._states = list(states)

    def async_all(self, domain: str | None = None) -> list[_State]:
        if domain is None:
            return list(self._states)
        return [state for state in self._states if state.entity_id.startswith(f"{domain}.")]


def _ids(rooms: list) -> list[list[str]]:
    return [[state.entity_id for state in states] for _name, states in rooms]


class FloorQueryTests(unittest.TestCase):
    def test_filtered_window_query_uses_ha_state_matcher(self) -> None:
        for filters in ({"device_class": {"value": "window"}}, {"state": {"value": "on"}}, {"response": {"value": "list"}}):
            slots = {"area": {"value": "kantoor"}, "domain": {"value": "binary_sensor"}, **filters}
            with patch.object(floor_query, "area_status_rooms") as rooms:
                self.assertIsNone(floor_query.place_status_rooms(object(), slots, lambda _: True))
                rooms.assert_not_called()

    def test_floor_status_collects_areas_on_floor(self) -> None:
        living = _State("light.wohnzimmer", "on", "Wohnzimmer")
        kitchen = _State("light.kuche", "off", "Küche")
        weather = _State("weather.openweathermap", "sunny", "OpenWeather")
        hass = SimpleNamespace(states=_States(living, kitchen, weather))
        living_area = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        kitchen_area = SimpleNamespace(id="kuche", name="Küche", floor_id="wohnung")
        technik = SimpleNamespace(id="technik", name="Technik", floor_id=None)
        floor = SimpleNamespace(floor_id="wohnung", name="Wohnung", aliases=["zuhause"])
        entries = {
            living.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            kitchen.entity_id: SimpleNamespace(area_id="kuche", device_id=None),
            weather.entity_id: SimpleNamespace(area_id="technik", device_id=None),
        }
        with (
            patch.object(floor_query, "resolve_floor", return_value=floor),
            patch.object(floor_query, "areas_on_floor", return_value=[kitchen_area, living_area, technik]),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rooms = floor_query.floor_status_rooms(hass, "wohnung", "", lambda _id: True)
        names = [name for name, _states in rooms]
        self.assertEqual(names, ["Küche", "Wohnzimmer"])
        self.assertEqual(_ids(rooms), [["light.kuche"], ["light.wohnzimmer"]])

    def test_floor_status_collects_sockets_and_presence(self) -> None:
        plug = _State("switch.wz_plug", "on", "Stecker")
        occ = _State("binary_sensor.wz_occ", "off", "Präsenz", device_class="occupancy")
        hass = SimpleNamespace(states=_States(plug, occ))
        living = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        floor = SimpleNamespace(floor_id="wohnung", name="Wohnung", aliases=[])
        entries = {
            plug.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            occ.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
        }
        with (
            patch.object(floor_query, "resolve_floor", return_value=floor),
            patch.object(floor_query, "areas_on_floor", return_value=[living]),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rooms = floor_query.floor_status_rooms(hass, "wohnung", "", lambda _id: True)
        self.assertEqual(_ids(rooms), [["switch.wz_plug", "binary_sensor.wz_occ"]])

    def test_area_status_collects_the_area(self) -> None:
        living = _State("light.wohnzimmer", "on", "Wohnzimmer")
        plug = _State("switch.wz_plug", "off", "Stecker")
        hass = SimpleNamespace(states=_States(living, plug))
        area = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        entries = {
            living.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            plug.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
        }
        with (
            patch.object(floor_query, "resolve_area", return_value=area),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rooms = floor_query.area_status_rooms(hass, "wohnzimmer", "", lambda _id: True)
        self.assertEqual([name for name, _states in rooms], ["Wohnzimmer"])
        self.assertEqual(_ids(rooms), [["light.wohnzimmer", "switch.wz_plug"]])

    def test_place_status_uses_area_not_ha_fallback(self) -> None:
        living = _State("light.wohnzimmer", "on", "Wohnzimmer")
        hass = SimpleNamespace(states=_States(living))
        area = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        entries = {living.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None)}
        with (
            patch.object(floor_query, "resolve_area", return_value=area),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rooms = floor_query.place_status_rooms(hass, {"area": {"value": "wohnzimmer"}}, lambda _id: True)
        self.assertEqual(_ids(rooms), [["light.wohnzimmer"]])

    def test_empty_floor_is_still_a_place_query(self) -> None:
        hass = SimpleNamespace(states=_States())
        floor = SimpleNamespace(floor_id="wohnung", name="Wohnung", aliases=[])
        with (
            patch.object(floor_query, "resolve_floor", return_value=floor),
            patch.object(floor_query, "areas_on_floor", return_value=[]),
        ):
            rooms = floor_query.place_status_rooms(
                hass, {"floor": {"value": "wohnung"}}, lambda _id: True
            )
        self.assertEqual(rooms, [])

    def test_domain_filter_keeps_only_lights(self) -> None:
        living = _State("light.wohnzimmer", "on", "Wohnzimmer")
        plug = _State("switch.wz_plug", "off", "Stecker")
        cover = _State("cover.wz_rollo", "opening", "Rollo")
        hass = SimpleNamespace(states=_States(living, plug, cover))
        area = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        floor = SimpleNamespace(floor_id="wohnung", name="Wohnung", aliases=[])
        entries = {
            living.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            plug.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            cover.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
        }
        with (
            patch.object(floor_query, "resolve_floor", return_value=floor),
            patch.object(floor_query, "areas_on_floor", return_value=[area]),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rooms = floor_query.place_status_rooms(
                hass, {"floor": {"value": "wohnung"}, "domain": {"value": "light"}}, lambda _id: True
            )
        self.assertEqual(_ids(rooms), [["light.wohnzimmer"]])

    def test_floor_temperature_prefers_sensor_per_area(self) -> None:
        living_sensor = _State(
            "sensor.heizung_wohnzimmer_air_temperature_2",
            "21.5",
            "WZ Temp",
            device_class="temperature",
        )
        living_climate = _State(
            "climate.better_thermostat_wohnzimmer",
            "heat",
            "Heizung Wohnzimmer",
            current_temperature=20,
        )
        kitchen = _State(
            "sensor.esszimmer_heizung_esszimmer_air_temperature",
            "22",
            "EZ Temp",
            device_class="temperature",
        )
        cpu = _State("sensor.cpu_temperature", "64", "CPU", device_class="temperature")
        sat = _State("sensor.satellite1_temperature", "40", "Satellite1 Temperature", device_class="temperature")
        hass = SimpleNamespace(states=_States(living_sensor, living_climate, kitchen, cpu, sat))
        living_area = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        kitchen_area = SimpleNamespace(id="esszimmer", name="Esszimmer", floor_id="wohnung")
        floor = SimpleNamespace(floor_id="wohnung", name="Wohnung", aliases=[])
        entries = {
            living_sensor.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            living_climate.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
            kitchen.entity_id: SimpleNamespace(area_id="esszimmer", device_id=None),
            cpu.entity_id: SimpleNamespace(area_id="technik", device_id=None),
            sat.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None),
        }
        with (
            patch.object(floor_query, "resolve_floor", return_value=floor),
            patch.object(floor_query, "areas_on_floor", return_value=[living_area, kitchen_area]),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rooms = floor_query.floor_temperature_rooms(hass, "wohnung", lambda _id: True)
        picked = {name: states[0].entity_id for name, states in rooms}
        self.assertEqual(
            picked,
            {
                "Wohnzimmer": living_sensor.entity_id,
                "Esszimmer": kitchen.entity_id,
            },
        )
        self.assertNotIn("CPU", picked)

    def test_template_rooms_include_floor_and_temp(self) -> None:
        living = _State(
            "sensor.heizung_wohnzimmer_air_temperature_2",
            "21.5",
            "WZ Temp",
            device_class="temperature",
        )
        hass = SimpleNamespace(states=_States(living))
        area = SimpleNamespace(id="wohnzimmer", name="Wohnzimmer", floor_id="wohnung")
        areas = SimpleNamespace(async_list_areas=lambda: [area])
        entries = {living.entity_id: SimpleNamespace(area_id="wohnzimmer", device_id=None)}
        with (
            patch("homeassistant.helpers.area_registry.async_get", return_value=areas),
            patch("homeassistant.helpers.entity_registry.async_get", return_value=SimpleNamespace(async_get=entries.get)),
        ):
            rows = floor_query.area_temperature_context(hass, lambda _id: True)
        self.assertEqual(
            rows,
            [{"area_id": "wohnzimmer", "name": "Wohnzimmer", "floor": "wohnung", "temp": "21.5"}],
        )

    def test_entity_area_falls_back_to_parent_device(self) -> None:
        hass = SimpleNamespace()
        entry = SimpleNamespace(area_id=None, device_id="child")
        child = SimpleNamespace(id="child", area_id=None, via_device_id="parent")
        parent = SimpleNamespace(id="parent", area_id="wohnzimmer", via_device_id=None)
        devices = {"child": child, "parent": parent}
        with (
            patch(
                "homeassistant.helpers.entity_registry.async_get",
                return_value=SimpleNamespace(async_get=lambda _entity_id: entry),
            ),
            patch(
                "homeassistant.helpers.device_registry.async_get",
                return_value=SimpleNamespace(async_get=devices.get),
            ),
        ):
            self.assertEqual(floor_query.entity_area_id(hass, "light.decke"), "wohnzimmer")

    def test_floor_alias_resolves(self) -> None:
        floor = SimpleNamespace(floor_id="wohnung", name="Wohnung", aliases=["zuhause", "home"])
        registry = SimpleNamespace(
            async_get_floor=lambda _key: None,
            floors={"wohnung": floor},
        )
        with patch("homeassistant.helpers.floor_registry.async_get", return_value=registry):
            self.assertIs(floor_query.resolve_floor(object(), "zuhause"), floor)
            self.assertIs(floor_query.resolve_floor(object(), "Wohnung"), floor)


if __name__ == "__main__":
    unittest.main()
