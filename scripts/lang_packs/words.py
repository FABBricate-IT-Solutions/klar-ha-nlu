"""The words and spoken sentences of every locale: one JSON file per locale in words/.

Edit the JSON file to change a word or a sentence, then run generate.py. Each file is split
into sections; a section a locale does not need is left out and falls back in the module that
reads it. `notes` is free text for people and is never read.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from lang_packs.tiers import BETA, REFERENCE

FOLDER = Path(__file__).with_name("words")


def _load() -> dict[str, dict[str, Any]]:
    """Listed locales first, in the order of tiers.py; it is the order of the generated files."""
    listed = [*REFERENCE, *BETA]
    found = sorted(path.stem for path in FOLDER.glob("*.json"))
    if missing := set(listed) - set(found):
        raise SystemExit(f"no words/ file for {sorted(missing)}")
    order = listed + [code for code in found if code not in listed]
    return {code: json.loads((FOLDER / f"{code}.json").read_text(encoding="utf-8")) for code in order}


LOCALES = _load()


def table(section: str) -> dict[str, Any]:
    """One section of every locale that has it."""
    return {code: words[section] for code, words in LOCALES.items() if section in words}


def tuples(rows: list[list[Any]]) -> list[tuple[Any, ...]]:
    """JSON has no tuples; the generator compares and hashes (word, meaning) pairs."""
    return [tuple(row) for row in rows]
