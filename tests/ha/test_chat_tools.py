#!/usr/bin/env python3
"""Tests for Assist chat tool schemas and mandatory tool-calling prompts."""

from __future__ import annotations

import asyncio
import importlib
import sys
import types
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
PKG_DIR = ROOT / "custom_components" / "klar_nlu"


def _load_chat_tools():
    if "custom_components" not in sys.modules:
        cc = types.ModuleType("custom_components")
        cc.__path__ = [str(ROOT / "custom_components")]  # type: ignore[attr-defined]
        sys.modules["custom_components"] = cc
    if "custom_components.klar_nlu" not in sys.modules:
        pkg = types.ModuleType("custom_components.klar_nlu")
        pkg.__path__ = [str(PKG_DIR)]  # type: ignore[attr-defined]
        sys.modules["custom_components.klar_nlu"] = pkg
    return importlib.import_module("custom_components.klar_nlu.chat_tools")


chat_tools = _load_chat_tools()


class ChatToolsPromptTests(unittest.TestCase):
    def test_schemas_require_always_calling_lookup_and_news(self) -> None:
        tools = chat_tools.chat_tool_schemas(web_lookup=True, news_briefing=True)
        by_name = {tool["function"]["name"]: tool["function"]["description"] for tool in tools}
        self.assertEqual(set(by_name), {"klar.lookup", "klar.news"})
        self.assertIn("Always call this", by_name["klar.lookup"])
        self.assertIn("Always call this", by_name["klar.news"])

    def test_german_prompt_is_mandatory_and_spoken(self) -> None:
        tools = chat_tools.chat_tool_schemas(web_lookup=True, news_briefing=True)
        for pack in ("de", "de-AT", "de-CH"):
            prompt = chat_tools.chat_tool_prompt(pack, tools)
            self.assertIn("Du MUSST", prompt)
            self.assertNotIn("Du darfst", prompt)
            self.assertIn("klar.lookup", prompt)
            self.assertIn("klar.news", prompt)
            self.assertIn("Markdown", prompt)

    def test_non_german_languages_share_mandatory_prompt(self) -> None:
        tools = chat_tools.chat_tool_schemas(web_lookup=True, news_briefing=True)
        for pack in ("en", "en-GB", "fr", "es", "ja", "ar"):
            prompt = chat_tools.chat_tool_prompt(pack, tools)
            self.assertIn("You MUST call", prompt)
            self.assertNotIn("You may use", prompt)
            self.assertIn("klar.lookup", prompt)
            self.assertIn("klar.news", prompt)
            self.assertIn("markdown", prompt)

    def test_single_tool_prompt_omits_disabled_tool(self) -> None:
        lookup_only = chat_tools.chat_tool_schemas(web_lookup=True, news_briefing=False)
        de_prompt = chat_tools.chat_tool_prompt("de", lookup_only)
        self.assertIn("klar.lookup", de_prompt)
        self.assertNotIn("klar.news", de_prompt)

        news_only = chat_tools.chat_tool_schemas(web_lookup=False, news_briefing=True)
        en_prompt = chat_tools.chat_tool_prompt("en", news_only)
        self.assertIn("klar.news", en_prompt)
        self.assertNotIn("klar.lookup", en_prompt)

    def test_tool_prefix_hold_releases_normal_speech_and_blocks_tool_lines(self) -> None:
        self.assertIs(chat_tools._tool_prefix_hold("Mir"), True)
        self.assertIs(chat_tools._tool_prefix_hold("KLAR"), False)
        self.assertIs(chat_tools._tool_prefix_hold("KLAR_PARSE: licht an"), None)
        self.assertIs(chat_tools._tool_prefix_hold("KLAR_ACT: HassTurnOn"), None)

    def test_stream_assist_with_chat_tools_streams_and_handles_tool_event(self) -> None:
        tools = chat_tools.chat_tool_schemas(web_lookup=True, news_briefing=True)
        deltas: list[dict[str, str]] = []

        class _FakeChatLog:
            content: list[object] = []

            async def async_add_delta_content_stream(self, _agent_id, stream):
                async for item in stream:
                    deltas.append(item)
                return True

        async def _fake_chat_events(*_a, **_kw):
            yield {"type": "delta", "text": "Mir"}
            yield {"type": "delta", "text": " geht es gut."}

        with patch.object(chat_tools, "iter_engine_assist_events", side_effect=_fake_chat_events):
            res = asyncio.run(
                chat_tools.stream_assist_with_chat_tools(
                    None, "Wie geht es dir?", "de", "default",
                    tools=tools, chat_log=_FakeChatLog(), agent_id="conversation.klar_nlu", publish=True,
                )
            )
        self.assertEqual(res, ("Mir geht es gut.", False, True))
        self.assertEqual(deltas, [{"role": "assistant"}, {"content": "Mir"}, {"content": " geht es gut."}])

        deltas.clear()

        async def _fake_tool_events(*_a, **_kw):
            yield {"type": "tool", "tool": "klar.parse", "text": "Heizung Wohnzimmer auf 25 Grad."}

        with patch.object(chat_tools, "iter_engine_assist_events", side_effect=_fake_tool_events):
            res = asyncio.run(
                chat_tools.stream_assist_with_chat_tools(
                    None, "Heiß auf 25 Grad", "de", "default",
                    tools=tools, nlu_rag=True, chat_log=_FakeChatLog(), agent_id="conversation.klar_nlu", publish=True,
                )
            )
        self.assertEqual(res, ("KLAR_PARSE: Heizung Wohnzimmer auf 25 Grad.", False, False))
        self.assertEqual(deltas, [])

    def test_prompt_echo_never_speaks_and_automatically_runs_lookup_on_first_turn(self) -> None:
        tools = chat_tools.chat_tool_schemas(web_lookup=True, news_briefing=True)
        deltas: list[dict[str, str]] = []
        round_idx = 0
        tool_calls_run: list[tuple[str, str]] = []

        class _FakeChatLog:
            content: list[object] = []

            async def async_add_delta_content_stream(self, _agent_id, stream):
                async for item in stream:
                    deltas.append(item)
                return True

        async def _fake_events(*_a, **kw):
            nonlocal round_idx
            round_idx += 1
            if round_idx == 1:
                # Model erroneously parrots the system tool prompt instead of issuing a tool call.
                yield {"type": "delta", "text": "Rufe "}
                yield {"type": "delta", "text": "klar.lookup auf bei Wissensfragen zu Personen, Ämtern, Orten, Zahlen oder Weltfakten — erfinde keine Fakten ohne Abruf."}
                return
            # Round 2 receives the real fetched lookup facts and speaks the real answer.
            self.assertTrue(kw.get("tool_messages"))
            yield {"type": "delta", "text": "Staatsoberhaupt der Vereinigten Staaten ist Donald Trump."}

        async def _fake_run_tool(_hass, _pack, name, arguments, **_kw):
            tool_calls_run.append((name, arguments))
            return "Staatsoberhaupt von Vereinigte Staaten ist Donald Trump."

        with (
            patch.object(chat_tools, "iter_engine_assist_events", side_effect=_fake_events),
            patch.object(chat_tools, "run_chat_tool", side_effect=_fake_run_tool),
        ):
            res = asyncio.run(
                chat_tools.stream_assist_with_chat_tools(
                    None, "Wer ist der Präsident der USA?", "de", "default",
                    tools=tools, chat_log=_FakeChatLog(), agent_id="conversation.klar_nlu", publish=True,
                )
            )
        self.assertEqual(res, ("Staatsoberhaupt der Vereinigten Staaten ist Donald Trump.", True, True))
        self.assertEqual(len(tool_calls_run), 1)
        self.assertEqual(tool_calls_run[0][0], "klar.lookup")
        # Prompt echo must NEVER reach the streamed TTS deltas.
        spoken_stream = "".join(d.get("content", "") for d in deltas)
        self.assertNotIn("klar.lookup", spoken_stream.lower())
        self.assertEqual(spoken_stream, "Staatsoberhaupt der Vereinigten Staaten ist Donald Trump.")

        # Normal German replies starting with "Du musst" are NOT blocked.
        self.assertIs(chat_tools._tool_prefix_hold("Du musst Wasser kochen."), True)


if __name__ == "__main__":
    unittest.main()
