"""Follow-up, topic and request words of the news briefing, one row per generated pack.

de and en are hand-written in src/lang/packs. Their regional packs read the
same word lists from those Rust files, so the two never drift apart.
"""

from __future__ import annotations

import re
from collections.abc import Sequence
from pathlib import Path

from lang_packs.news_row import row as news_row
from lang_packs.news_row import words
from lang_packs.words import table

_PACKS = Path(__file__).resolve().parents[2] / "src" / "lang" / "packs"


def _strings(block: str) -> list[str]:
    return re.findall(r'"((?:[^"\\]|\\.)*)"', block)


def _hand(code: str) -> dict:
    """The follow-up lists of a hand-written pack, read from its news.rs."""
    source = (_PACKS / code / "news.rs").read_text(encoding="utf-8")

    def field(name: str) -> list[str]:
        found = re.search(rf"\b{name}: &\[(.*?)\]", source, re.S)
        return _strings(found.group(1)) if found else []

    glue = re.search(r"const GLUE: &\[&str\] = &\[(.*?)\];", source, re.S)
    topics = re.search(r"\btopics: &\[(.*?)\n    \]", source, re.S)
    return {
        "follow": field("follow"),
        "story": field("story"),
        "about": field("about"),
        "about_after": field("about_after"),
        "topics": re.findall(r'\("([^"]+)", "([^"]+)"\)', topics.group(1)) if topics else [],
        "glue": _strings(glue.group(1)) if glue else [],
    }


def hand_nudge(code: str) -> str:
    """The spoken "want more on one of them?" line of a hand-written pack."""
    source = (_PACKS / code / "news.rs").read_text(encoding="utf-8")
    return _strings(re.search(r"\bnudge: (\".*?\"),\n", source).group(1))[0]


def _regional(parent: str, say: Sequence[str], want: Sequence[str], open: bool, **extra: str) -> dict:
    base = _hand(parent)
    for key, text in extra.items():
        base[key] = base.get(key, []) + words(text)
    return {**base, "news": base.get("news", []), "say": say, "want": want, "open": open}


def _flow(row: dict) -> dict:
    return _regional(**row) if "parent" in row else news_row(**row)


_ROWS = table("news_follow")
# Hand-written packs: only the sentences of the generated regression test live in words/.
HAND = {code: row for code, row in _ROWS.items() if code in {"de", "en"}}
FLOW = {code: _flow(row) for code, row in _ROWS.items() if code not in HAND}


def weak_status(status: list[str]) -> list[str]:
    """Generated packs list "what" as their status word. Beside the news it is a plain question word."""
    return [word for word in status if word not in {"status", "state", "etat", "zustand"}]
