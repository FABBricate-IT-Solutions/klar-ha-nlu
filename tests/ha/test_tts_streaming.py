#!/usr/bin/env python3
"""Unit tests for Klar Voice native Home Assistant streaming TTS (without real HA runtime)."""

from __future__ import annotations

import asyncio
import importlib.util
import struct
import sys
import types
import unittest
from pathlib import Path
from typing import Any
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
PKG = ROOT / "custom_components" / "klar_nlu"
TEST_PKG = "klar_tts_streaming_test"


def _module(name: str) -> types.ModuleType:
    mod = types.ModuleType(name)
    mod.__path__ = []
    return mod


def _load_tts_module() -> types.ModuleType:
    package = _module(TEST_PKG)
    package.__path__ = [str(PKG)]
    aio = _module("aiohttp")

    class _ClientTimeout:
        def __init__(self, **kwargs: Any) -> None:
            self.kwargs = kwargs

    aio.ClientTimeout = _ClientTimeout  # type: ignore[attr-defined]

    ha = _module("homeassistant")
    ha_comp = _module("homeassistant.components")
    ha_tts = _module("homeassistant.components.tts")

    class _BaseTts:
        pass

    ha_tts.TextToSpeechEntity = _BaseTts  # type: ignore[attr-defined]
    ha_tts.TtsAudioType = tuple  # type: ignore[attr-defined]

    ha_ce = _module("homeassistant.config_entries")
    ha_ce.ConfigEntry = object  # type: ignore[attr-defined]
    ha_core = _module("homeassistant.core")
    ha_core.HomeAssistant = object  # type: ignore[attr-defined]
    ha_helpers = _module("homeassistant.helpers")
    ha_aio = _module("homeassistant.helpers.aiohttp_client")
    ha_aio.async_get_clientsession = lambda _h: None  # type: ignore[attr-defined]
    ha_dr = _module("homeassistant.helpers.device_registry")
    ha_dr.DeviceInfo = dict  # type: ignore[attr-defined]
    ha_ep = _module("homeassistant.helpers.entity_platform")
    ha_ep.AddEntitiesCallback = Any  # type: ignore[attr-defined]

    stub_modules: dict[str, Any] = {
        TEST_PKG: package,
        "aiohttp": aio,
        "homeassistant": ha,
        "homeassistant.components": ha_comp,
        "homeassistant.components.tts": ha_tts,
        "homeassistant.config_entries": ha_ce,
        "homeassistant.core": ha_core,
        "homeassistant.helpers": ha_helpers,
        "homeassistant.helpers.aiohttp_client": ha_aio,
        "homeassistant.helpers.device_registry": ha_dr,
        "homeassistant.helpers.entity_platform": ha_ep,
    }
    with patch.dict(sys.modules, stub_modules):
        for mod_name, rel in (
            (f"{TEST_PKG}.languages", "languages.py"),
            (f"{TEST_PKG}.const", "const.py"),
            (f"{TEST_PKG}.tts", "tts.py"),
        ):
            spec = importlib.util.spec_from_file_location(mod_name, PKG / rel)
            assert spec and spec.loader
            m = importlib.util.module_from_spec(spec)
            sys.modules[mod_name] = m
            spec.loader.exec_module(m)
        return sys.modules[f"{TEST_PKG}.tts"]


klar_tts = _load_tts_module()


class _FakeContent:
    def __init__(self, chunks: list[bytes]) -> None:
        self._chunks = chunks

    async def iter_chunked(self, _n: int):
        for c in self._chunks:
            yield c


class _FakeResp:
    def __init__(self, chunks: list[bytes], sr: int = 16_000) -> None:
        self.status = 200
        self.headers = {"x-sample-rate": str(sr)}
        self.content = _FakeContent(chunks)
        self.released = False

    def release(self) -> None:
        self.released = True


class _FakeSession:
    def __init__(self) -> None:
        self.calls: list[dict[str, Any]] = []

    async def post(self, url: str, json: dict[str, Any], headers: dict[str, str], timeout: Any):
        self.calls.append({"url": url, "json": json})
        return _FakeResp([b"\x01\x00" * 16, b"\x02\x00" * 16], sr=json.get("sample_rate") or 24_000)


class TestKlarTtsStreaming(unittest.TestCase):
    def test_streaming_wav_header_is_valid_riff_pcm(self) -> None:
        hdr = klar_tts.build_streaming_wav_header(16_000, 1)
        self.assertEqual(len(hdr), 44)
        self.assertEqual(hdr[:4], b"RIFF")
        self.assertEqual(hdr[8:12], b"WAVE")
        self.assertEqual(hdr[12:16], b"fmt ")
        self.assertEqual(hdr[36:40], b"data")
        (riff_sz,) = struct.unpack("<I", hdr[4:8])
        channels, sr, byte_rate, block_align, bits = struct.unpack("<HIIHH", hdr[22:36])
        self.assertEqual(riff_sz, 0xFFFFFFFF)
        self.assertEqual(channels, 1)
        self.assertEqual(sr, 16_000)
        self.assertEqual(byte_rate, 32_000)
        self.assertEqual(block_align, 2)
        self.assertEqual(bits, 16)

    def test_clause_splitter_preserves_decimals_and_times(self) -> None:
        buf = "Es sind 24,3 Grad um 14:30 Uhr. Wie geht es dir? "
        ready, rest = klar_tts.pop_ready_clauses(buf, flush=False)
        self.assertEqual(
            ready,
            [
                "Es sind 24,3 Grad um 14:30 Uhr.",
                "Wie geht es dir?",
            ],
        )
        self.assertEqual(rest.strip(), "")

    def test_clause_splitter_breaks_long_comma_clauses_early(self) -> None:
        buf = "Mir geht es heute richtig gut, danke der Nachfrage"
        ready, rest = klar_tts.pop_ready_clauses(buf, flush=False)
        self.assertEqual(ready, ["Mir geht es heute richtig gut,"])
        self.assertEqual(rest.strip(), "danke der Nachfrage")
        tail, empty = klar_tts.pop_ready_clauses(rest, flush=True)
        self.assertEqual(tail, ["danke der Nachfrage"])
        self.assertEqual(empty, "")

    def test_async_stream_tts_audio_streams_single_wav_header_across_clauses(self) -> None:
        hass = types.SimpleNamespace(data={}, config=types.SimpleNamespace(language="de"))
        entry = types.SimpleNamespace(entry_id="e1", options={}, data={"url": "http://127.0.0.1:10520"})
        ent = klar_tts.KlarVoiceTTSEntity(hass, entry)
        fake_sess = _FakeSession()
        orig_getter = klar_tts.async_get_clientsession
        klar_tts.async_get_clientsession = lambda _h: fake_sess
        try:
            async def _tokens():
                yield "Mir geht es gut, danke der Nachfrage. "
                yield "Wie kann ich helfen?"

            async def _run():
                req = klar_tts.TTSAudioRequest(
                    language="de",
                    options={"preferred_format": "wav", "preferred_sample_rate": 16_000, "preferred_sample_channels": 1},
                    message_gen=_tokens(),
                )
                resp = await ent.async_stream_tts_audio(req)
                self.assertEqual(resp.extension, "wav")
                chunks = [c async for c in resp.data_gen]
                return chunks

            chunks = asyncio.run(_run())
            self.assertEqual(len(fake_sess.calls), 2)
            self.assertTrue(fake_sess.calls[0]["url"].endswith("/api/v2/voice/tts/stream"))
            self.assertEqual(fake_sess.calls[0]["json"]["sample_rate"], 16_000)
            self.assertEqual(fake_sess.calls[0]["json"]["format"], "pcm")
            raw = b"".join(chunks)
            self.assertEqual(raw[:4], b"RIFF")
            self.assertEqual(raw.count(b"RIFF"), 1)
            self.assertEqual(len(raw), 44 + 128)
        finally:
            klar_tts.async_get_clientsession = orig_getter


if __name__ == "__main__":
    unittest.main()
