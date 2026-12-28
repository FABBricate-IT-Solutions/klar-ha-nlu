"""The Assist lexicon of every generated locale, built from the `lexicon` section of words/."""

from __future__ import annotations

from typing import Any

from lang_packs.core import C, pack
from lang_packs.native_apply import apply_native
from lang_packs.voices import PERSONALITY_KEYS
from lang_packs.words import table, tuples

BUILTINS = [
    {
        "code": "de",
        "mod": "de",
        "native": "Deutsch",
        "script": "Latn",
        "variants": ["de", "de-DE"],
        "path": "packs::de::PACK",
    },
    {
        "code": "en",
        "mod": "en",
        "native": "English",
        "script": "Latn",
        "variants": ["en", "en-US"],
        "path": "packs::en::PACK",
    },
]

# Python keywords and builtins among the parameters of pack().
_TRAILING = frozenset({"open", "set", "list", "and", "or", "all"})
_PAIRS = frozenset({"rooms", "colors", "numbers", "smoke", "extra_verbs", "strip_pairs", "scene_synonyms"})


def _core(code: str, words: dict[str, Any]) -> dict[str, Any]:
    """`core` spells out every field (French, Dutch); the others leave the replies to pack()."""
    full = "core" in words
    row = dict(words["core"] if full else words)
    if "personality" in row:
        row["personality"] = [row["personality"].get(key, []) for key in PERSONALITY_KEYS]
    for key in _PAIRS & row.keys():
        if key != "numbers" or full:
            row[key] = tuples(row[key])
    if "add" in row:
        row["add"] = {key: [tuple(item) if isinstance(item, list) else item for item in rows] for key, rows in row["add"].items()}
    if full:
        return C(code, speech_d=row.pop("speech"), chat_d=row.pop("chat"), **row)
    return pack(code, **{f"{key}_" if key in _TRAILING else key: value for key, value in row.items()})


ALL_CORES = [_core(code, words) for code, words in table("lexicon").items()]
for _item in ALL_CORES:
    apply_native(_item)
