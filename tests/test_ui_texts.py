#!/usr/bin/env python3
"""The checker for the translated UI texts finds what it promises to find."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

from ui_texts import fixed, flatten, nest, problems, ts_texts  # noqa: E402

SOURCE = """export const en = {
  short: "Say \\"hi\\"",
  long:
    "{count} devices",
  single: 'It\\'s "on"',
  phrases: [
    { say: "a", expect: "b" },
  ],
};
export const other = {
  elsewhere: "x",
};
"""


class UiTextsTests(unittest.TestCase):
    def test_reads_the_strings_of_one_typescript_object(self) -> None:
        self.assertEqual(
            ts_texts(SOURCE, "en"), {"short": 'Say "hi"', "long": "{count} devices", "single": 'It\'s "on"'}
        )

    def test_refuses_an_entry_it_cannot_read(self) -> None:
        with self.assertRaises(SystemExit):
            ts_texts("export const en = {\n  a: `x`,\n};\n", "en")

    def test_names_missing_unknown_empty_and_changed_texts(self) -> None:
        english = {"a": "A", "b": "{n} of {total}", "c": "C"}
        found = problems({"b": "{n}", "c": " ", "d": "D"}, english)
        self.assertEqual([line.split()[0] for line in found], ["a", "b", "c", "d"])
        self.assertEqual(problems({"a": "Ä", "b": "{total}: {n}", "c": "C"}, english), [])

    def test_fix_keeps_translations_and_adds_new_keys_in_english(self) -> None:
        self.assertEqual(fixed({"a": "Ä", "gone": "x"}, {"new": "New", "a": "A"}), {"a": "Ä", "new": "New"})

    def test_nested_files_survive_the_round_trip(self) -> None:
        tree = {"config": {"step": {"title": "T"}, "error": "E"}}
        self.assertEqual(nest(flatten(tree)), tree)


if __name__ == "__main__":
    unittest.main()
