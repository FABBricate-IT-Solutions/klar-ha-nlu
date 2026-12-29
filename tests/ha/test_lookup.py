#!/usr/bin/env python3
"""Home Assistant glue tests for the engine-backed factual lookup client."""

from __future__ import annotations

import asyncio
import importlib
import sys
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PKG_DIR = ROOT / "custom_components" / "klar_nlu"


def _load_lookup():
    if "custom_components" not in sys.modules:
        cc = types.ModuleType("custom_components")
        cc.__path__ = [str(ROOT / "custom_components")]  # type: ignore[attr-defined]
        sys.modules["custom_components"] = cc
    if "custom_components.klar_nlu" not in sys.modules:
        pkg = types.ModuleType("custom_components.klar_nlu")
        pkg.__path__ = [str(PKG_DIR)]  # type: ignore[attr-defined]
        sys.modules["custom_components.klar_nlu"] = pkg
    return importlib.import_module("custom_components.klar_nlu.lookup")


lookup = _load_lookup()


class _FakeResponse:
    def __init__(self, status: int, payload: object) -> None:
        self.status = status
        self._payload = payload

    async def __aenter__(self) -> _FakeResponse:
        return self

    async def __aexit__(self, *_args: object) -> None:
        return None

    def raise_for_status(self) -> None:
        if self.status >= 400:
            raise RuntimeError(f"HTTP {self.status}")

    async def json(self) -> object:
        return self._payload


class _FakeSession:
    def __init__(self, responses: list[_FakeResponse]) -> None:
        self._responses = list(responses)
        self.calls: list[tuple[str, dict[str, object]]] = []

    def post(self, url: str, *, json: dict[str, object], **_kwargs: object) -> _FakeResponse:
        self.calls.append((url, json))
        return self._responses.pop(0)


class LookupClientTests(unittest.TestCase):
    def test_fallback_miss_matches_pack(self) -> None:
        self.assertEqual(lookup.lookup_miss("de"), "Dazu habe ich keine aktuelle Quelle.")
        self.assertEqual(lookup.lookup_miss("de-AT"), "Dazu habe ich keine aktuelle Quelle.")
        self.assertEqual(lookup.lookup_miss("fr"), "Je n'ai pas de source à jour pour ça.")
        self.assertEqual(lookup.lookup_miss("en"), "I don't have a current source for that.")

    def test_lookup_and_ground_call_engine_routes(self) -> None:
        fact = "Die Hauptstadt von Deutschland ist Berlin."
        session = _FakeSession(
            [
                _FakeResponse(
                    200,
                    {"facts": [fact], "instruction": "Nur Quelle.", "miss": "Keine Quelle.", "source_speech": fact},
                ),
                _FakeResponse(200, {"grounded": False, "speech": fact}),
            ]
        )
        ctx = asyncio.run(
            lookup.lookup_answer_context(None, "de", "Was ist die Hauptstadt von Deutschland?", url="http://127.0.0.1:10520", session=session)
        )
        self.assertIsNotNone(ctx)
        assert ctx is not None
        self.assertEqual(ctx["facts"], [fact])
        self.assertEqual(session.calls[0][0], "http://127.0.0.1:10520/api/v2/lookup")

        spoken = asyncio.run(
            lookup.ground_lookup_reply(
                None,
                "Was ist die Hauptstadt von Deutschland?",
                "München.",
                [fact],
                url="http://127.0.0.1:10520",
                session=session,
            )
        )
        self.assertEqual(spoken, fact)
        self.assertEqual(session.calls[1][0], "http://127.0.0.1:10520/api/v2/lookup/ground")

    def test_disabled_engine_route_returns_none(self) -> None:
        session = _FakeSession([_FakeResponse(403, {})])
        ctx = asyncio.run(lookup.lookup_answer_context(None, "de", "Test?", url="http://127.0.0.1:10520", session=session))
        self.assertIsNone(ctx)

    def test_conversation_offers_lookup_as_a_chat_tool(self) -> None:
        src = (ROOT / "custom_components" / "klar_nlu" / "conversation.py").read_text(encoding="utf-8")
        tools = (ROOT / "custom_components" / "klar_nlu" / "chat_tools.py").read_text(encoding="utf-8")
        self.assertIn("chat_tool_schemas", src)
        self.assertIn("stream_assist_with_chat_tools", src)
        self.assertIn("self._web_lookup()", src)
        self.assertNotIn('reason == "out_of_domain"', src)
        self.assertIn("klar.lookup", tools)
        self.assertIn("lookup_answer_context", tools)
        body = src[src.index("async def _sourced_answer") : src.index("async def _briefing")]
        self.assertIn("lookup_answer_context", body)
        self.assertIn("publish=False", body)
        self.assertIn("ground_lookup_reply", body)

    def test_web_lookup_and_news_briefing_default_off(self) -> None:
        settings = (ROOT / "src" / "types" / "settings.rs").read_text(encoding="utf-8")
        self.assertIn("pub web_lookup: bool", settings)
        self.assertIn("pub news_briefing: bool", settings)
        self.assertIn("web_lookup: false", settings)
        self.assertIn("news_briefing: false", settings)
        conv = (ROOT / "custom_components" / "klar_nlu" / "conversation.py").read_text(encoding="utf-8")
        self.assertIn("self._news_briefing()", conv)
        self.assertIn('self._engine_settings().get("web_lookup")', conv)
        self.assertIn('self._engine_settings().get("news_briefing")', conv)


if __name__ == "__main__":
    unittest.main()
