#!/usr/bin/env python3
"""Tests for Assist chat tool schemas and mandatory tool-calling prompts."""

from __future__ import annotations

import importlib
import sys
import types
import unittest
from pathlib import Path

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


if __name__ == "__main__":
    unittest.main()
