#!/usr/bin/env python3
"""Stdlib tests for hardened Home Assistant media dispatch."""

from __future__ import annotations

import importlib.util
import sys
import types
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import AsyncMock, Mock, patch

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = "klar_dispatch_test"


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


def _load_dispatch() -> types.ModuleType:
    homeassistant = _module("homeassistant")
    components = _module("homeassistant.components")
    conversation = types.ModuleType("homeassistant.components.conversation")
    conversation.ConversationInput = object
    core = types.ModuleType("homeassistant.core")
    core.HomeAssistant = object
    helpers = _module("homeassistant.helpers")
    intent = types.ModuleType("homeassistant.helpers.intent")
    intent.async_handle = AsyncMock()
    area_registry = types.ModuleType("homeassistant.helpers.area_registry")
    area_registry.async_get = Mock()
    entity_registry = types.ModuleType("homeassistant.helpers.entity_registry")
    entity_registry.async_get = Mock()
    floor_registry = types.ModuleType("homeassistant.helpers.floor_registry")
    floor_registry.async_get = Mock()
    device_registry = types.ModuleType("homeassistant.helpers.device_registry")
    device_registry.async_get = Mock()
    helpers.intent = intent
    helpers.area_registry = area_registry
    helpers.entity_registry = entity_registry
    helpers.floor_registry = floor_registry
    helpers.device_registry = device_registry
    package = _module(PACKAGE)
    modules = {
        "homeassistant": homeassistant,
        "homeassistant.components": components,
        "homeassistant.components.conversation": conversation,
        "homeassistant.core": core,
        "homeassistant.helpers": helpers,
        "homeassistant.helpers.intent": intent,
        "homeassistant.helpers.area_registry": area_registry,
        "homeassistant.helpers.entity_registry": entity_registry,
        "homeassistant.helpers.floor_registry": floor_registry,
        "homeassistant.helpers.device_registry": device_registry,
        PACKAGE: package,
    }
    with patch.dict(sys.modules, modules):
        _load(f"{PACKAGE}.clock_speech", "clock_speech.py")
        _load(f"{PACKAGE}.speech_place", "speech_place.py")
        _load("clock_speech", "clock_speech.py")
        _load("speech_place", "speech_place.py")
        _load(f"{PACKAGE}.speech", "speech.py")
        _load(f"{PACKAGE}.speech_locale", "speech_locale.py")
        _load(f"{PACKAGE}.calendar_session", "calendar_session.py")
        _load("calendar_session", "calendar_session.py")
        package.calendar_entity = _load(f"{PACKAGE}.calendar_entity", "calendar_entity.py")
        package.calendar_say = _load(f"{PACKAGE}.calendar_say", "calendar_say.py")
        _load("calendar_entity", "calendar_entity.py")
        _load("calendar_say", "calendar_say.py")
        _load(f"{PACKAGE}.calendar_ha", "calendar_ha.py")
        _load(f"{PACKAGE}.languages", "languages.py")
        _load(f"{PACKAGE}.const", "const.py")
        _load(f"{PACKAGE}.lang_select", "lang_select.py")
        _load(f"{PACKAGE}.intents", "intents.py")
        _load(f"{PACKAGE}.speech_status_device", "speech_status_device.py")
        _load(f"{PACKAGE}.speech_status", "speech_status.py")
        _load(f"{PACKAGE}.floor_query", "floor_query.py")
        _load(f"{PACKAGE}.dispatch_result", "dispatch_result.py")
        _load(f"{PACKAGE}.dispatch_table", "dispatch_table.py")
        _load(f"{PACKAGE}.refine", "refine.py")
        _load(f"{PACKAGE}.stream", "stream.py")
        _load(f"{PACKAGE}.engine_llm", "engine_llm.py")
        _load(f"{PACKAGE}.speech_snapshot", "speech_snapshot.py")
        _load(f"{PACKAGE}.units", "units.py")
        _load(f"{PACKAGE}.speech_render", "speech_render.py")
        _load(f"{PACKAGE}.weather_forecast", "weather_forecast.py")
        media = _load(f"{PACKAGE}.dispatch_media", "dispatch_media.py")
        timer = _load(f"{PACKAGE}.dispatch_timer", "dispatch_timer.py")
        return _load(f"{PACKAGE}.dispatch", "dispatch.py"), media, timer


dispatch, dispatch_media, dispatch_timer = _load_dispatch()


class _State:
    def __init__(self, entity_id: str, state: str = "playing", **attrs: object) -> None:
        self.entity_id = entity_id
        self.state = state
        self.name = str(attrs.get("friendly_name") or entity_id)
        self.attributes = dict(attrs)


class _States:
    def __init__(self, *states: _State) -> None:
        self._states = {state.entity_id: state for state in states}

    def get(self, entity_id: str) -> _State | None:
        return self._states.get(entity_id)

    def async_all(self, domain: str | None = None) -> list[_State]:
        if domain is None:
            return list(self._states.values())
        return [state for state in self._states.values() if state.entity_id.startswith(f"{domain}.")]


def _hass(*states: _State) -> SimpleNamespace:
    return SimpleNamespace(states=_States(*states), services=SimpleNamespace(async_call=AsyncMock()))


def _input(text: str = "test", device_id: str | None = None, satellite_id: str | None = None) -> SimpleNamespace:
    return SimpleNamespace(
        text=text,
        context=object(),
        language="de",
        device_id=device_id,
        satellite_id=satellite_id,
    )


def _item(name: str, **slots: object) -> dict[str, object]:
    return {
        "name": name,
        "slots": [{"name": key, "value": value} for key, value in slots.items()],
    }


class DispatchTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self) -> None:
        dispatch.intent.async_handle = AsyncMock()
        media = dispatch_media
        spoken = AsyncMock(return_value="ok.")
        self._speech_patches = [
            patch.object(dispatch, "spoken_after_execute", new=spoken),
            patch.object(media, "spoken_after_execute", new=spoken),
            patch.object(media, "try_engine_speech", new=spoken),
            patch.object(dispatch_timer, "spoken_after_execute", new=spoken),
        ]
        for item in self._speech_patches:
            item.start()

    def tearDown(self) -> None:
        for item in reversed(self._speech_patches):
            item.stop()

    async def test_media_status_uses_entity_state_directly(self) -> None:
        player = _State(
            "media_player.wohnzimmer",
            media_title="One",
            media_artist="U2",
            friendly_name="Wohnzimmer",
        )
        hass = _hass(player)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item(
                "HassGetState",
                entity_id=player.entity_id,
                media_status="now_playing",
            ),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_area_only_media_status_never_falls_back_to_lights(self) -> None:
        hass = _hass(_State("light.wohnzimmer", "on", friendly_name="Licht"))
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassGetState", area="wohnzimmer", media_status="now_playing"),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertFalse(spoken.ok)
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_queue_requires_media_player_entity(self) -> None:
        player = _State("media_player.wohnzimmer", friendly_name="Wohnzimmer")
        hass = _hass(player)
        hass.services.async_call.return_value = {"items": []}
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("MassGetQueue", entity_id=player.entity_id),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("music_assistant", "get_queue"))
        self.assertEqual(call.kwargs["target"], {"entity_id": player.entity_id})

        no_target = _hass(player)
        spoken = await dispatch.handle_intent(
            no_target,
            _input(),
            _item("MassGetQueue", area="wohnzimmer"),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertFalse(spoken.ok)
        no_target.services.async_call.assert_not_awaited()

    async def test_unexposed_media_action_does_not_fall_back(self) -> None:
        player = _State("media_player.wohnzimmer", friendly_name="Wohnzimmer")
        hass = _hass(player)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassMediaPause", entity_id=player.entity_id),
            "de",
            None,
            lambda _entity_id: False,
        )
        self.assertFalse(spoken.ok)
        hass.services.async_call.assert_not_awaited()
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_unexposed_media_queries_are_blocked(self) -> None:
        player = _State("media_player.wohnzimmer", friendly_name="Wohnzimmer")
        for item in (
            _item(
                "HassGetState",
                entity_id=player.entity_id,
                media_status="volume",
            ),
            _item("MassGetQueue", entity_id=player.entity_id),
        ):
            with self.subTest(name=item["name"]):
                hass = _hass(player)
                spoken = await dispatch.handle_intent(
                    hass,
                    _input(),
                    item,
                    "de",
                    None,
                    lambda _entity_id: False,
                )
                self.assertFalse(spoken.ok)
                hass.services.async_call.assert_not_awaited()

    async def test_unavailable_media_player_is_not_controlled(self) -> None:
        player = _State(
            "media_player.wohnzimmer",
            "unavailable",
            friendly_name="Wohnzimmer",
        )
        hass = _hass(player)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassMediaNext", entity_id=player.entity_id),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertFalse(spoken.ok)
        hass.services.async_call.assert_not_awaited()

    async def test_search_and_play_on_mass_player_uses_music_assistant(self) -> None:
        player = _State(
            "media_player.wohnzimmer",
            mass_player_type="player",
            friendly_name="Wohnzimmer",
            media_title="In the End",
            media_artist="Linkin Park",
        )
        hass = _hass(player)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item(
                "HassMediaSearchAndPlay",
                entity_id=player.entity_id,
                search_query="linkin park",
            ),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("music_assistant", "play_media"))
        self.assertEqual(call.args[2]["media_id"], "linkin park")
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_mass_play_rejects_weak_title_match(self) -> None:
        player = _State(
            "media_player.wohnzimmer",
            mass_player_type="player",
            friendly_name="Wohnzimmer",
            media_title="Marry Me (Live Berlin Wuhlheide)",
            media_artist="Peter Fox",
        )
        hass = _hass(player)
        with patch.object(dispatch_media.asyncio, "sleep", new=AsyncMock()):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item(
                    "MassPlayMedia",
                    entity_id=player.entity_id,
                    media_id="Ich will nicht nach Berlin",
                ),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertFalse(spoken.ok)
        self.assertEqual(spoken.error, "mass_wrong_match")

    async def test_mass_play_retries_without_media_type(self) -> None:
        player = _State(
            "media_player.wohnzimmer",
            mass_player_type="player",
            friendly_name="Wohnzimmer",
            media_title="Ich will nicht nach Berlin",
            media_artist="Kraftklub",
        )
        hass = _hass(player)

        async def _call(domain: str, service: str, data: dict, **kwargs: object) -> None:
            del domain, service, kwargs
            if "media_type" in data:
                raise RuntimeError("typed search failed")

        hass.services.async_call = AsyncMock(side_effect=_call)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item(
                "MassPlayMedia",
                entity_id=player.entity_id,
                media_id="Ich will nicht nach Berlin",
                media_type="track",
            ),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        self.assertEqual(hass.services.async_call.await_count, 2)
        self.assertNotIn("media_type", hass.services.async_call.await_args.args[2])

    def test_media_query_match_helpers(self) -> None:
        wrong = _State(
            "media_player.x",
            media_title="Marry Me (Live Berlin Wuhlheide)",
            media_artist="Peter Fox",
        )
        right = _State(
            "media_player.x",
            media_title="Ich will nicht nach Berlin",
            media_artist="Kraftklub",
        )
        self.assertFalse(dispatch_media.media_query_matches("Ich will nicht nach Berlin", wrong))
        self.assertTrue(dispatch_media.media_query_matches("Ich will nicht nach Berlin", right))
        self.assertTrue(dispatch_media.media_query_matches("Musik", wrong))
        empty = _State("media_player.x", friendly_name="Wohnzimmer")
        self.assertFalse(dispatch_media.media_query_matches("infinite library playlist", empty))
        self.assertTrue(dispatch_media.media_query_matches("Musik", empty))

    async def test_unpause_uses_media_play_service(self) -> None:
        player = _State("media_player.wohnzimmer", "paused", friendly_name="Wohnzimmer")
        hass = _hass(player)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassMediaUnpause", entity_id=player.entity_id),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("media_player", "media_play"))
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_volume_uses_media_player_service(self) -> None:
        player = _State("media_player.wohnzimmer", friendly_name="Wohnzimmer")
        hass = _hass(player)
        with patch.object(dispatch, "spoken_after_execute", new=AsyncMock(return_value="Wohnzimmer auf 35 Prozent.")):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item(
                    "HassSetVolume",
                    entity_id=player.entity_id,
                    volume_level=35,
                ),
                "de",
                None,
                lambda _entity_id: True,
            )
        dispatch.intent.async_handle.assert_not_awaited()
        hass.services.async_call.assert_awaited()
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("media_player", "volume_set"))
        self.assertEqual(call.args[2].get("volume_level"), 0.35)
        self.assertTrue(spoken.ok)
        self.assertIn("35 Prozent", spoken.speech or "")

    async def test_cover_uses_open_close_services(self) -> None:
        cover = _State("cover.wohnzimmer_rollo", friendly_name="Wohnzimmer Rollo")
        hass = _hass(cover)
        with patch.object(dispatch, "spoken_after_execute", new=AsyncMock(return_value="Wohnzimmer Rollo ist an.")):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassTurnOn", entity_id=cover.entity_id, domain="cover"),
                "de",
                None,
                lambda _entity_id: True,
            )
        dispatch.intent.async_handle.assert_not_awaited()
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("cover", "open_cover"))
        self.assertTrue(spoken.ok)

    async def test_transfer_rejects_missing_or_identical_source(self) -> None:
        target = _State(
            "media_player.wohnzimmer",
            friendly_name="Wohnzimmer",
        )
        for source in (None, "media_player.missing", target.entity_id):
            with self.subTest(source=source):
                hass = _hass(target)
                spoken = await dispatch.handle_intent(
                    hass,
                    _input(),
                    _item(
                        "MassTransferQueue",
                        entity_id=target.entity_id,
                        source_player=source,
                    ),
                    "de",
                    None,
                    lambda _entity_id: True,
                )
                self.assertFalse(spoken.ok)
                hass.services.async_call.assert_not_awaited()

    async def test_window_list_preserves_filters_and_strips_response_for_ha(self) -> None:
        hass = _hass()
        dispatch.intent.async_handle.return_value = SimpleNamespace(matched_states=[], unmatched_states=[])
        spoken = await dispatch.handle_intent(hass, _input(),
            _item("HassGetState", domain="binary_sensor", device_class="window", state="on", response="list"),
            "nl", None, lambda _: True)
        self.assertTrue(spoken.ok)
        slots = dispatch.intent.async_handle.await_args.args[3]
        self.assertEqual({key: val["value"] for key, val in slots.items()},
            {"domain": "binary_sensor", "device_class": "window", "state": "on"})
        hass.services.async_call.assert_not_awaited()

    async def test_climate_get_strips_entity_id_for_ha(self) -> None:
        climate = _State(
            "climate.better_thermostat_wohnzimmer",
            "off",
            friendly_name="Heizung Wohnzimmer",
            current_temperature=26.2,
            temperature_unit="°C",
        )
        hass = _hass(climate)
        dispatch.intent.async_handle.return_value = SimpleNamespace(
            matched_states=[climate],
            unmatched_states=[],
            success_results=[],
            response_type="query_answer",
        )
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassClimateGetTemperature", entity_id=climate.entity_id, domain="climate"),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        slots = dispatch.intent.async_handle.await_args.args[3]
        self.assertNotIn("entity_id", slots)
        self.assertNotIn("domain", slots)
        self.assertEqual(slots["name"]["value"], "Heizung Wohnzimmer")

    async def test_climate_get_reads_state_when_ha_intent_fails(self) -> None:
        climate = _State(
            "climate.better_thermostat_wohnzimmer",
            "off",
            friendly_name="Heizung Wohnzimmer",
            current_temperature=26.2,
            temperature_unit="°C",
        )
        hass = _hass(climate)
        dispatch.intent.async_handle.side_effect = Exception("extra keys not allowed")
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassClimateGetTemperature", entity_id=climate.entity_id, domain="climate"),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_awaited()

    async def test_area_turn_on_uses_ha_area_name(self) -> None:
        hass = _hass()
        dispatch.intent.async_handle.return_value = object()
        with (
            patch.object(dispatch, "area_label", return_value="Wohnzimmer"),
            patch.object(dispatch, "spoken_after_execute", new=AsyncMock(return_value="Licht im Wohnzimmer an.")),
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassTurnOn", area="wohnzimmer", domain="light"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        slots = dispatch.intent.async_handle.await_args.args[3]
        self.assertEqual(slots["area"]["value"], "Wohnzimmer")
        self.assertEqual(slots["domain"]["value"], "light")

    async def test_generic_named_light_turns_on_by_entity_id(self) -> None:
        light = _State("light.kuche_kuche", "off", friendly_name="Licht")
        hass = _hass(light)
        with patch.object(dispatch, "spoken_after_execute", new=AsyncMock(return_value="Licht ist an.")):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassTurnOn", entity_id=light.entity_id, area="kuche", domain="light"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_not_awaited()
        hass.services.async_call.assert_awaited()
        args = hass.services.async_call.await_args
        self.assertEqual(args.args[:2], ("light", "turn_on"))
        self.assertEqual(args.args[2]["entity_id"], "light.kuche_kuche")

    async def test_climate_set_calls_set_temperature(self) -> None:
        climate = _State(
            "climate.better_thermostat_wohnzimmer",
            "off",
            friendly_name="Heizung Wohnzimmer",
            temperature=6.0,
        )
        hass = _hass(climate)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassClimateSetTemperature", entity_id=climate.entity_id, temperature=21),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_not_awaited()
        hass.services.async_call.assert_awaited()
        args = hass.services.async_call.await_args
        self.assertEqual(args.args[:2], ("climate", "set_temperature"))
        self.assertEqual(args.args[2]["entity_id"], climate.entity_id)
        self.assertEqual(args.args[2]["temperature"], 21.0)
        # H-11: do not force hvac_mode heat (cool-only units, already-heating units).
        self.assertNotIn("hvac_mode", args.args[2])
        self.assertNotIn("nicht geklappt", (spoken.speech or "").lower())

    async def test_relative_temperature_step_adds_to_current_target(self) -> None:
        climate = _State(
            "climate.better_thermostat_wohnzimmer",
            "heat",
            friendly_name="Heizung Wohnzimmer",
            temperature=21.0,
        )
        hass = _hass(climate)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassClimateSetTemperature", entity_id=climate.entity_id, temperature_step=1),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        args = hass.services.async_call.await_args
        self.assertEqual(args.args[:2], ("climate", "set_temperature"))
        self.assertEqual(args.args[2]["temperature"], 22.0)

    async def test_relative_dim_sends_brightness_step(self) -> None:
        light = _State("light.wohnzimmer", "on", friendly_name="Wohnzimmer Licht", brightness=80)
        hass = _hass(light)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassLightSet", entity_id=light.entity_id, brightness_step="down"),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        args = hass.services.async_call.await_args
        self.assertEqual(args.args[:2], ("light", "turn_on"))
        self.assertEqual(args.args[2]["brightness_step_pct"], -15)
        self.assertNotIn("brightness_pct", args.args[2])

    async def test_warm_white_uses_kelvin_not_color_name(self) -> None:
        light = _State("light.wohnzimmer", "on", friendly_name="Wohnzimmer Licht")
        hass = _hass(light)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassLightSet", entity_id=light.entity_id, color="warmwhite"),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        args = hass.services.async_call.await_args
        self.assertEqual(args.args[2]["color_temp_kelvin"], 2700)
        self.assertNotIn("color_name", args.args[2])
        self.assertNotIn("rgb_color", args.args[2])

    async def test_light_set_without_entity_does_not_claim_success(self) -> None:
        hass = _hass()
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassLightSet", brightness=100),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertFalse(spoken.ok)
        self.assertEqual(spoken.error, "missing_entity")
        hass.services.async_call.assert_not_awaited()
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_area_light_set_turns_on_every_bulb(self) -> None:
        left = _State("light.bad_left", "off", friendly_name="Bad links")
        right = _State("light.bad_right", "off", friendly_name="Bad rechts")
        hass = _hass(left, right)
        with patch.object(dispatch, "area_status_rooms", return_value=[("Bad", [left, right])]):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Licht im Bad auf 40 Prozent"),
                _item("HassLightSet", area="bad", brightness=40),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(hass.services.async_call.await_count, 2)
        called = {call.args[2]["entity_id"] for call in hass.services.async_call.await_args_list}
        self.assertEqual(called, {left.entity_id, right.entity_id})
        for call in hass.services.async_call.await_args_list:
            self.assertEqual(call.args[:2], ("light", "turn_on"))
            self.assertEqual(call.args[2]["brightness_pct"], 40)
            self.assertIsNotNone(call.kwargs.get("context"))
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_floor_light_set_fans_out_per_bulb(self) -> None:
        living = _State("light.wohnzimmer", "off", friendly_name="Wohnzimmer")
        kitchen = _State("light.kuche", "off", friendly_name="Küche")
        hass = _hass(living, kitchen)
        floor = SimpleNamespace(name="Wohnung")
        with (
            patch.object(dispatch, "floor_status_rooms", return_value=[("Wohnzimmer", [living]), ("Küche", [kitchen])]),
            patch.object(dispatch, "resolve_floor", return_value=floor),
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Licht in der Wohnung aus? nein, blau"),
                _item("HassLightSet", floor="wohnung", color="blue"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(hass.services.async_call.await_count, 2)
        called = {call.args[2]["entity_id"] for call in hass.services.async_call.await_args_list}
        self.assertEqual(called, {living.entity_id, kitchen.entity_id})
        for call in hass.services.async_call.await_args_list:
            self.assertEqual(call.args[2]["color_name"], "blue")

    async def test_area_light_set_without_lights_fails(self) -> None:
        hass = _hass()
        with patch.object(dispatch, "area_status_rooms", return_value=[]):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassLightSet", area="bad", brightness=100),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertFalse(spoken.ok)
        self.assertEqual(spoken.error, "no_lights_in_area")
        hass.services.async_call.assert_not_awaited()

    async def test_area_light_set_skips_unexposed_bulbs(self) -> None:
        exposed_light = _State("light.bad_left", "off", friendly_name="Bad links")
        hidden = _State("light.bad_hidden", "off", friendly_name="Bad versteckt")
        hass = _hass(exposed_light, hidden)

        def rooms(_hass: object, _area: str, _domain: str, exposed: object) -> list[tuple[str, list[_State]]]:
            chosen = [state for state in (exposed_light, hidden) if exposed(state.entity_id)]
            return [("Bad", chosen)] if chosen else []

        with patch.object(dispatch, "area_status_rooms", side_effect=rooms):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassLightSet", area="bad", brightness=80),
                "de",
                None,
                lambda entity_id: entity_id != hidden.entity_id,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(hass.services.async_call.await_count, 1)
        self.assertEqual(hass.services.async_call.await_args.args[2]["entity_id"], exposed_light.entity_id)

    async def test_area_climate_set_updates_every_thermostat(self) -> None:
        living = _State(
            "climate.wohnzimmer",
            "heat",
            friendly_name="Heizung Wohnzimmer",
            temperature=19.0,
        )
        bedroom = _State(
            "climate.schlafzimmer",
            "heat",
            friendly_name="Heizung Schlafzimmer",
            temperature=18.0,
        )
        hass = _hass(living, bedroom)
        with patch.object(dispatch, "climate_states_in_area", return_value=[living, bedroom]):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassClimateSetTemperature", area="wohnung", temperature=21),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(hass.services.async_call.await_count, 2)
        called = {call.args[2]["entity_id"] for call in hass.services.async_call.await_args_list}
        self.assertEqual(called, {living.entity_id, bedroom.entity_id})
        for call in hass.services.async_call.await_args_list:
            self.assertEqual(call.args[:2], ("climate", "set_temperature"))
            self.assertEqual(call.args[2]["temperature"], 21.0)

    async def test_idle_kitchen_music_starts_mass_playback(self) -> None:
        player = _State(
            "media_player.kuchenbereich",
            "idle",
            mass_player_type="player",
            friendly_name="Küche Player",
            volume_level=0.33,
        )
        hass = _hass(player)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassMediaUnpause", entity_id=player.entity_id),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertTrue(spoken.ok)
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("music_assistant", "play_media"))
        self.assertEqual(call.args[2]["media_id"], "Musik")
        self.assertEqual(call.kwargs["target"], {"entity_id": player.entity_id})
        self.assertNotIn("volume_level", call.args[2])

    async def test_lab_turn_on_without_entity_keeps_the_plan(self) -> None:
        hass = _hass()
        dispatch.intent.async_handle.return_value = object()
        with (
            patch.object(dispatch, "area_label", return_value="Wohnzimmer"),
            patch.object(dispatch, "spoken_after_execute", new=AsyncMock(return_value="Fernseher an.")),
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Fernseher im Wohnzimmer"),
                _item("HassTurnOn", domain="media_player", area="wohnzimmer"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_awaited()
        self.assertEqual(dispatch.intent.async_handle.await_args.args[2], "HassTurnOn")

    async def test_lab_turn_on_runs_the_bound_player(self) -> None:
        player = _State("media_player.lg_dsn9yg_8909", "idle", friendly_name="Wohnzimmer")
        hass = _hass(player)
        with patch.object(dispatch, "spoken_after_execute", new=AsyncMock(return_value="Wohnzimmer an.")):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Fernseher im Wohnzimmer"),
                _item("HassTurnOn", entity_id=player.entity_id),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        hass.services.async_call.assert_awaited()
        args = hass.services.async_call.await_args
        self.assertEqual(args.args[:2], ("media_player", "turn_on"))
        self.assertEqual(args.args[2]["entity_id"], player.entity_id)

    async def test_idle_alexa_kitchen_starts_text_command(self) -> None:
        player = _State("media_player.kuchenbereich_2", "idle", friendly_name="Küchenbereich", volume_level=0.33)
        hass = _hass(player)
        entry = SimpleNamespace(platform="alexa_devices", device_id="kitchen-echo")
        with patch.object(dispatch_media.entity_registry, "async_get", return_value=SimpleNamespace(async_get=lambda _id: entry)):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Musik in der Küche"),
                _item("HassMediaUnpause", entity_id=player.entity_id),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        call = hass.services.async_call.await_args
        self.assertEqual(call.args[:2], ("alexa_devices", "send_text_command"))
        self.assertEqual(call.args[2]["device_id"], "kitchen-echo")
        self.assertEqual(call.args[2]["text_command"], "spiel Musik")
        self.assertNotIn("volume_level", call.args[2])

    async def test_unavailable_tv_turn_on_does_not_claim_success(self) -> None:
        tv = _State("media_player.wohnzimmer_tv", "unavailable", friendly_name="Wohnzimmer TV")
        hass = _hass(tv)
        spoken = await dispatch.handle_intent(
            hass,
            _input(),
            _item("HassTurnOn", entity_id=tv.entity_id),
            "de",
            None,
            lambda _entity_id: True,
        )
        self.assertFalse(spoken.ok)
        self.assertEqual(spoken.error, "media_unavailable")
        hass.services.async_call.assert_not_awaited()
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_area_climate_get_reads_room_states_when_ha_fails(self) -> None:
        climate = _State(
            "climate.better_thermostat_schlafzimmer",
            "off",
            friendly_name="Heizung Schlafzimmer",
            current_temperature=21.5,
            temperature_unit="°C",
        )
        hass = _hass(climate)
        dispatch.intent.async_handle.side_effect = Exception("no match")
        with (
            patch.object(dispatch, "area_label", return_value="Schlafzimmer"),
            patch.object(dispatch, "climate_states_in_area", return_value=[climate]),
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassClimateGetTemperature", area="schlafzimmer", domain="climate"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_awaited()

    async def test_floor_status_speaks_each_area(self) -> None:
        living = _State("light.wohnzimmer", "on", friendly_name="Wohnzimmer")
        kitchen = _State("light.kuche", "off", friendly_name="Küche")
        hass = _hass(living, kitchen)
        with patch.object(
            dispatch,
            "place_status_rooms",
            return_value=[("Wohnzimmer", [living]), ("Küche", [kitchen])],
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassGetState", floor="wohnung"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(spoken.speech, "ok.")
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_area_status_uses_place_speech(self) -> None:
        living = _State("light.wohnzimmer", "on", friendly_name="Wohnzimmer")
        hass = _hass(living)
        with patch.object(
            dispatch,
            "place_status_rooms",
            return_value=[("Wohnzimmer", [living])],
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input(),
                _item("HassGetState", area="wohnzimmer"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(spoken.speech, "ok.")
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_empty_floor_does_not_call_ha(self) -> None:
        hass = _hass()
        with patch.object(dispatch, "place_status_rooms", return_value=[]):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Wie ist der Status der Wohnung"),
                _item("HassGetState", floor="wohnung"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(spoken.speech, "ok.")
        dispatch.intent.async_handle.assert_not_awaited()

    async def test_floor_temperature_does_not_call_ha(self) -> None:
        living = _State(
            "sensor.heizung_wohnzimmer_air_temperature_2",
            "21.5",
            friendly_name="WZ",
            device_class="temperature",
        )
        hass = _hass(living)
        with patch.object(
            dispatch,
            "floor_temperature_rooms",
            return_value=[("Wohnzimmer", [living])],
        ):
            spoken = await dispatch.handle_intent(
                hass,
                _input("Wie ist die Temperatur der Wohnung?"),
                _item("HassClimateGetTemperature", floor="wohnung"),
                "de",
                None,
                lambda _entity_id: True,
            )
        self.assertTrue(spoken.ok)
        self.assertEqual(spoken.speech, "ok.")
        dispatch.intent.async_handle.assert_not_awaited()

    def test_non_weather_intent_does_not_forward_utterance(self) -> None:
        user = SimpleNamespace(text="What's on my calendar tomorrow?")
        self.assertEqual(dispatch.intent_query_text(user, "HassSetVolume", {}), "HassSetVolume")
        self.assertEqual(
            dispatch.intent_query_text(user, "HassGetState", {"domain": {"value": "calendar"}}),
            "HassGetState",
        )
        self.assertEqual(
            dispatch.intent_query_text(user, "HassGetState", {"entity_id": {"value": "weather.home"}}),
            "HassGetState",
        )

    async def test_timer_without_satellite_uses_helper(self) -> None:
        hass = _hass(_State("timer.5min_warten", "idle", friendly_name="5min warten"))
        spoken = await dispatch.handle_intent(
            hass,
            _input("Starte einen Timer für 30 Sekunden"),
            _item("HassStartTimer", seconds="30"),
            "de",
            None,
            lambda _entity_id: False,
        )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_not_awaited()
        hass.services.async_call.assert_awaited_once_with(
            "timer",
            "start",
            {"entity_id": "timer.5min_warten", "duration": "00:00:30"},
            blocking=True,
        )

    async def test_timer_decrease_without_satellite_uses_helper(self) -> None:
        hass = _hass(_State("timer.5min_warten", "active", friendly_name="5min warten"))
        spoken = await dispatch.handle_intent(
            hass,
            _input("verringere den Timer um 10 Sekunden"),
            _item("HassDecreaseTimer", seconds=10),
            "de",
            None,
            lambda _entity_id: False,
        )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_not_awaited()
        hass.services.async_call.assert_awaited_once_with(
            "timer",
            "change",
            {"entity_id": "timer.5min_warten", "duration": "-00:00:10"},
            blocking=True,
        )

    async def test_timer_with_satellite_uses_ha_intent(self) -> None:
        hass = _hass(_State("timer.5min_warten", "idle", friendly_name="5min warten"))
        dispatch.intent.async_handle.return_value = SimpleNamespace()
        spoken = await dispatch.handle_intent(
            hass,
            _input("Timer starten", device_id="voice-sat"),
            _item("HassStartTimer", seconds=30),
            "de",
            None,
            lambda _entity_id: False,
        )
        self.assertTrue(spoken.ok)
        dispatch.intent.async_handle.assert_awaited()
        kwargs = dispatch.intent.async_handle.await_args.kwargs
        self.assertEqual(kwargs.get("device_id"), "voice-sat")
        hass.services.async_call.assert_not_awaited()

    async def test_timer_satellite_failure_falls_back_to_helper(self) -> None:
        hass = _hass(_State("timer.5min_warten", "idle", friendly_name="5min warten"))
        dispatch.intent.async_handle.side_effect = RuntimeError("TimersNotSupported")
        spoken = await dispatch.handle_intent(
            hass,
            _input("Timer starten", device_id="voice-sat"),
            _item("HassStartTimer", seconds=40),
            "de",
            None,
            lambda _entity_id: False,
        )
        self.assertTrue(spoken.ok)
        hass.services.async_call.assert_awaited()

    def test_timer_slots_coerce_duration_to_int(self) -> None:
        shaped, err = dispatch_timer.prepare_timer_slots(
            "HassStartTimer",
            {"seconds": {"value": "30"}, "entity_id": {"value": "timer.x"}},
        )
        self.assertIsNone(err)
        self.assertEqual(shaped["seconds"], {"value": 30})
        self.assertNotIn("entity_id", shaped)

    async def test_list_intents_reach_ha_with_item_and_list_name(self) -> None:
        for sent, expected in (
            ("HassListAddItem", "HassListAddItem"),
            ("HassListCompleteItem", "HassListCompleteItem"),
            ("HassListRemoveItem", "HassListRemoveItem"),
            ("HassShoppingListAddItem", "HassListAddItem"),
            ("HassShoppingListCompleteItem", "HassListCompleteItem"),
        ):
            with self.subTest(intent=sent):
                hass = _hass()
                dispatch.intent.async_handle = AsyncMock(
                    return_value=SimpleNamespace(matched_states=[], unmatched_states=[], success_results=[])
                )
                item = {"name": sent, "slots": [{"name": "name", "value": "shopping_list"}, {"name": "item", "value": "milk"}]}
                spoken = await dispatch.handle_intent(hass, _input(), item, "en", None, lambda _: True)
                self.assertTrue(spoken.ok)
                args = dispatch.intent.async_handle.await_args.args
                self.assertEqual(args[2], expected)
                self.assertEqual({key: val["value"] for key, val in args[3].items()}, {"name": "shopping_list", "item": "milk"})

    def test_list_remove_is_an_allowed_home_intent(self) -> None:
        home_intents = dispatch.list_slots.__globals__["home_intents"]
        kept = home_intents([_item("HassListRemoveItem", item="milk")])
        self.assertEqual([item["name"] for item in kept], ["HassListRemoveItem"])


if __name__ == "__main__":
    unittest.main()
