#!/usr/bin/env python3
"""A misspelled section in a words/ file would be ignored without a sound. This catches it."""

from __future__ import annotations

import re
import sys
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parents[1] / "scripts"
sys.path.insert(0, str(SCRIPTS))

from lang_packs.words import LOCALES  # noqa: E402

SECTION = re.compile(r'\btable\("(\w+)"\)')


class LangWords(unittest.TestCase):
    def test_every_section_is_read_by_the_generator(self) -> None:
        sources = (path.read_text(encoding="utf-8") for path in (SCRIPTS / "lang_packs").glob("*.py"))
        read = {name for source in sources for name in SECTION.findall(source)} | {"notes"}
        for code, words in LOCALES.items():
            with self.subTest(locale=code):
                self.assertEqual(sorted(words.keys() - read), [])

    def test_every_generated_locale_has_the_sections_without_a_fallback(self) -> None:
        for code in LOCALES.keys() - {"de", "en"}:
            with self.subTest(locale=code):
                self.assertLessEqual({"lexicon", "speech", "news", "news_follow"}, LOCALES[code].keys())


if __name__ == "__main__":
    unittest.main()
