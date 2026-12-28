#!/usr/bin/env python3
"""Home Assistant glue tests for the engine-backed news-briefing client."""

from __future__ import annotations

import asyncio
import importlib
import sys
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PKG_DIR = ROOT / "custom_components" / "klar_nlu"


def _load_news():
    if "custom_components" not in sys.modules:
        cc = types.ModuleType("custom_components")
        cc.__path__ = [str(ROOT / "custom_components")]  # type: ignore[attr-defined]
        sys.modules["custom_components"] = cc
    if "custom_components.klar_nlu" not in sys.modules:
        pkg = types.ModuleType("custom_components.klar_nlu")
        pkg.__path__ = [str(PKG_DIR)]  # type: ignore[attr-defined]
        sys.modules["custom_components.klar_nlu"] = pkg
    return importlib.import_module("custom_components.klar_nlu.news")


news = _load_news()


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


class NewsClientTests(unittest.TestCase):
    def test_feedreader_titles_and_urls(self) -> None:
        class Entry:
            data = {"url": "https://example.com/mine.xml"}

        class Config:
            def async_entries(self, domain: str) -> list:
                self.domain = domain
                return [Entry()]

        class Hass:
            data = {"feedreader": {"titles": ["Aus dem Reader"]}}
            config_entries = Config()

        titles, urls = news.feedreader_sources(Hass())
        self.assertEqual(titles, ["Aus dem Reader"])
        self.assertEqual(urls, ["https://example.com/mine.xml"])

    def test_prepare_and_compose_call_engine_routes(self) -> None:
        class Hass:
            data = {"feedreader": {"titles": ["Reader-Titel"]}}
            config_entries = None

        session = _FakeSession(
            [
                _FakeResponse(
                    200,
                    {"action": "briefing", "kind": "news", "headlines": ["Meldung 1"], "topic": "sport"},
                ),
                _FakeResponse(200, {"speech": "Intro. Meldung 1. Mehr erfahren?"}),
            ]
        )
        prepared = asyncio.run(
            news.prepare_news_briefing(
                Hass(),
                "de",
                utterance="sport nachrichten",
                earlier="",
                intro="Intro.",
                topic="lese sport vor",
                url="http://127.0.0.1:10520",
                session=session,
            )
        )
        self.assertIsNotNone(prepared)
        assert prepared is not None
        self.assertEqual(prepared["headlines"], ["Meldung 1"])
        self.assertEqual(prepared["topic"], "sport")
        self.assertEqual(session.calls[0][0], "http://127.0.0.1:10520/api/v2/news/prepare")
        self.assertEqual(session.calls[0][1]["reader_titles"], ["Reader-Titel"])

        spoken = asyncio.run(
            news.compose_news_briefing(
                Hass(),
                "de",
                intro="Intro.",
                llm="",
                headlines=["Meldung 1"],
                url="http://127.0.0.1:10520",
                session=session,
            )
        )
        self.assertEqual(spoken, "Intro. Meldung 1. Mehr erfahren?")
        self.assertEqual(session.calls[1][0], "http://127.0.0.1:10520/api/v2/news/compose")

    def test_disabled_engine_route_returns_none(self) -> None:
        session = _FakeSession([_FakeResponse(403, {})])
        prepared = asyncio.run(
            news.prepare_news_briefing(
                None,
                "de",
                utterance="nachrichten",
                earlier="",
                intro="Intro.",
                topic="",
                url="http://127.0.0.1:10520",
                session=session,
            )
        )
        self.assertIsNone(prepared)

    def test_briefing_is_one_reply_and_does_not_reopen_the_microphone(self) -> None:
        src = (ROOT / "custom_components" / "klar_nlu" / "conversation.py").read_text(encoding="utf-8")
        briefing = src[src.index("async def _briefing") : src.index("def _nlu_rag")]
        self.assertNotIn("announce(", briefing)
        self.assertEqual(briefing.count(', False, "chat")'), 2)
        self.assertNotIn(', True, "chat")', briefing)
        self.assertIn("prepare_news_briefing", briefing)
        self.assertIn("compose_news_briefing", briefing)


if __name__ == "__main__":
    unittest.main()
