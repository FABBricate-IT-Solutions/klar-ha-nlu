#!/usr/bin/env python3
"""Every non-Latin pack speaks and parses in its own script."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from lang_packs.lexicons import ALL_CORES
from lang_packs.words import table

SURFACES = table("native_script")


def _has_letters(text: str) -> bool:
    return any(char.isalpha() and not char.isascii() for char in text)


class ScriptLanguageTests(unittest.TestCase):
    def test_overlay_keeps_romanized_room_synonyms(self) -> None:
        ja = next(core for core in ALL_CORES if core["code"] == "ja")
        rooms = {token for token, _ha in ja["rooms"]}
        self.assertIn("リビング", rooms)
        self.assertIn("ribingu", rooms)

    def test_overlay_covers_script_families(self) -> None:
        needed = {
            "zh-CN",
            "zh-TW",
            "zh-HK",
            "ja",
            "ko",
            "th",
            "hi",
            "bn",
            "gu",
            "kn",
            "ml",
            "mr",
            "ta",
            "te",
            "pa",
            "ne",
            "hy",
            "ka",
            "mn",
        }
        self.assertEqual(needed, set(SURFACES))
        for code, row in SURFACES.items():
            with self.subTest(code=code):
                self.assertTrue(_has_letters(row["on"][0]), f"{code} on is still romanized")
                self.assertTrue(_has_letters(row["light"][0]), f"{code} light is still romanized")
                self.assertTrue(_has_letters(row["living"]), f"{code} living is still romanized")

    def test_assist_smokes_use_native_script(self) -> None:
        datasets = ROOT / "tests" / "datasets" / "assist"
        for code in SURFACES:
            path = datasets / code / "representative.yaml"
            raw = path.read_text(encoding="utf-8")
            with self.subTest(code=code):
                self.assertTrue(_has_letters(raw), f"{path} has no native letters")
                self.assertNotIn("tsukete", raw)
                self.assertNotIn("dakai", raw)
                self.assertNotIn("jalao", raw)
                self.assertNotIn("kyeo", raw)


if __name__ == "__main__":
    unittest.main()
