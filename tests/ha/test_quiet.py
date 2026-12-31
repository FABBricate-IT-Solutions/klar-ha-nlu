#!/usr/bin/env python3
"""Quiet-ack eligibility, chime bytes, and issue #683 deadlock prevention."""

from __future__ import annotations

import asyncio
import importlib.util
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]


def _load():
    path = ROOT / "custom_components" / "klar_nlu" / "quiet.py"
    spec = importlib.util.spec_from_file_location("klar_quiet", path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


quiet = _load()


def _ok(name: str, **slots: str) -> tuple[dict, list[dict]]:
    item = {"name": name, "slots": [{"name": key, "value": value} for key, value in slots.items()]}
    executed = {"outcome": "success", "steps": [{"intent": name, "status": "success"}]}
    return executed, [item]


class _FakeServices:
    def __init__(self, available: set[tuple[str, str]]) -> None:
        self.available = available
        self.calls: list[tuple[str, str, dict, dict | None, bool]] = []

    def has_service(self, domain: str, service: str) -> bool:
        return (domain, service) in self.available

    async def async_call(
        self,
        domain: str,
        service: str,
        data: dict,
        *,
        target: dict | None = None,
        blocking: bool = False,
    ) -> None:
        self.calls.append((domain, service, data, target, blocking))


class _FakeStates:
    def __init__(self, initial: dict[str, str]) -> None:
        self.map = dict(initial)

    def get(self, entity_id: str):
        val = self.map.get(entity_id)
        return types.SimpleNamespace(state=val) if val is not None else None


class _FakeBus:
    def __init__(self) -> None:
        self.events: list[tuple[str, dict]] = []

    def async_fire(self, event_type: str, data: dict) -> None:
        self.events.append((event_type, data))


class _FakeHass:
    def __init__(
        self,
        *,
        services: set[tuple[str, str]],
        states: dict[str, str] | None = None,
    ) -> None:
        self.services = _FakeServices(services)
        self.states = _FakeStates(states or {})
        self.bus = _FakeBus()
        self.config = types.SimpleNamespace(internal_url="http://ha.local:8123")
        self.bg_tasks: list[asyncio.Task] = []

    def async_create_background_task(self, coro, name: str):
        task = asyncio.create_task(coro, name=name)
        self.bg_tasks.append(task)
        return task


class QuietAckTests(unittest.TestCase):
    def test_area_light_on_off(self) -> None:
        on = _ok("HassTurnOn", area="wohnzimmer", domain="light")
        off = _ok("HassTurnOff", entity_id="light.wohnzimmer")
        self.assertTrue(quiet.quiet_ack_applies(*on, True))
        self.assertFalse(quiet.quiet_ack_applies(*on, False))
        self.assertFalse(quiet.quiet_ack_applies(*on))
        self.assertFalse(quiet.quiet_ack_applies(*off))

    def test_rejects_queries_and_scenes(self) -> None:
        query = _ok("HassGetState", area="wohnzimmer")
        scene = _ok("HassTurnOn", entity_id="scene.filmabend")
        climate = _ok("HassTurnOn", domain="climate", area="wohnzimmer")
        two = (
            {"outcome": "success", "steps": [{"status": "success"}, {"status": "success"}]},
            [{"name": "HassTurnOn", "slots": [{"name": "domain", "value": "light"}]}],
        )
        failed = (
            {"outcome": "error", "steps": [{"status": "error"}]},
            [{"name": "HassTurnOff", "slots": [{"name": "domain", "value": "light"}]}],
        )
        self.assertFalse(quiet.quiet_ack_applies(*query))
        self.assertFalse(quiet.quiet_ack_applies(*scene))
        self.assertFalse(quiet.quiet_ack_applies(*climate))
        self.assertFalse(quiet.quiet_ack_applies(*two))
        self.assertFalse(quiet.quiet_ack_applies(*failed))
        self.assertFalse(quiet.quiet_ack_applies(None, None))

    def test_chime_is_wav(self) -> None:
        blob = quiet.chime_wav()
        self.assertTrue(blob.startswith(b"RIFF"))
        self.assertIn(b"WAVE", blob[:16])
        self.assertGreater(len(blob), 1000)
        self.assertIs(quiet.chime_wav(), blob)

    def test_play_chime_never_deadlocks_active_satellite_pipeline_issue_683(self) -> None:
        """Issue #683: play_chime must return immediately while satellite is processing,
        wait for the satellite to return to idle in a detached task, and announce with blocking=False."""
        sat = "assist_satellite.living_room_show_off_2"
        hass = _FakeHass(
            services={("assist_satellite", "announce")},
            states={sat: "processing"},
        )
        user_input = types.SimpleNamespace(satellite_id=sat, device_id="dev-1")

        async def scenario() -> None:
            with (
                mock.patch.object(quiet, "_PIPELINE_EXIT_INITIAL_DELAY_S", 0.01),
                mock.patch.object(quiet, "_PIPELINE_EXIT_POLL_S", 0.01),
                mock.patch.object(quiet, "_PIPELINE_EXIT_MAX_WAIT_S", 0.5),
            ):
                # Must return immediately WITHOUT calling assist_satellite.announce yet!
                await quiet.play_chime(hass, user_input)
                self.assertEqual(hass.services.calls, [])
                self.assertEqual(len(hass.bg_tasks), 1)

                # While satellite is still processing, announce MUST NOT fire.
                await asyncio.sleep(0.03)
                self.assertEqual(hass.services.calls, [])

                # Pipeline completes and transitions satellite to idle -> chime dispatches non-blocking.
                hass.states.map[sat] = "idle"
                await asyncio.gather(*hass.bg_tasks)

            self.assertEqual(len(hass.services.calls), 1)
            domain, service, data, target, blocking = hass.services.calls[0]
            self.assertEqual((domain, service), ("assist_satellite", "announce"))
            self.assertEqual(target, {"entity_id": sat})
            self.assertFalse(blocking, "assist_satellite.announce MUST use blocking=False")
            self.assertEqual(data["media_id"], "http://ha.local:8123/api/klar_nlu/chime.wav")
            self.assertFalse(data["preannounce"])

        asyncio.run(scenario())

    def test_play_chime_skips_announce_if_satellite_remains_busy(self) -> None:
        """If the satellite stays busy (e.g. a new wakeword started), never interrupt it with announce."""
        sat = "assist_satellite.living_room_show_off_2"
        hass = _FakeHass(
            services={("assist_satellite", "announce")},
            states={sat: "listening"},
        )
        user_input = types.SimpleNamespace(satellite_id=sat, device_id="dev-1")

        async def scenario() -> None:
            with (
                mock.patch.object(quiet, "_PIPELINE_EXIT_INITIAL_DELAY_S", 0.01),
                mock.patch.object(quiet, "_PIPELINE_EXIT_POLL_S", 0.01),
                mock.patch.object(quiet, "_PIPELINE_EXIT_MAX_WAIT_S", 0.04),
            ):
                await quiet.play_chime(hass, user_input)
                await asyncio.gather(*hass.bg_tasks)

            self.assertEqual(hass.services.calls, [])
            self.assertEqual(hass.bus.events, [(quiet.EVENT_ACK, {"satellite_id": sat, "device_id": "dev-1"})])

        asyncio.run(scenario())

    def test_play_chime_prefers_esphome_ack_immediately_non_blocking(self) -> None:
        sat = "assist_satellite.kitchen_pe"
        hass = _FakeHass(
            services={("esphome", "kitchen_pe_play_ack"), ("assist_satellite", "announce")},
            states={sat: "processing"},
        )
        user_input = types.SimpleNamespace(satellite_id=sat, device_id="dev-2")

        async def scenario() -> None:
            await quiet.play_chime(hass, user_input)
            self.assertEqual(hass.bg_tasks, [])
            self.assertEqual(len(hass.services.calls), 1)
            domain, service, _data, _target, blocking = hass.services.calls[0]
            self.assertEqual((domain, service), ("esphome", "kitchen_pe_play_ack"))
            self.assertFalse(blocking)

        asyncio.run(scenario())


if __name__ == "__main__":
    unittest.main()
