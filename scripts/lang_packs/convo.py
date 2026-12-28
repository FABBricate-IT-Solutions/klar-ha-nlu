"""Conversation-suite tokens: too, percent, dim, warm white, quieter."""

from __future__ import annotations

from lang_packs.words import table

_LEVELS = table("levels")
_FALLBACK = {
    "too": "too",
    "percent": "percent",
    "dim": "dimmer darker",
    "medium": "medium",
    "warmwhite": "warmwhite",
    "quiet": "quieter",
}


def _row(code: str) -> dict[str, str]:
    return _LEVELS.get(code, _FALLBACK)


def pack_words(code: str) -> dict[str, list[str]]:
    return {key: words.split() if key == "dim" else [words] for key, words in _row(code).items()}


def with_warm_white(code: str, colors: list[tuple[str, str]]) -> list[tuple[str, str]]:
    if any(canon == "warmwhite" for _word, canon in colors):
        return colors
    warm = _row(code)["warmwhite"]
    return list(colors) + [(warm, "warmwhite")]


def also_tokens() -> list[str]:
    seen: set[str] = set()
    out = ["auch", "too", "also", "well"]
    for row in [*_LEVELS.values(), _FALLBACK]:
        too = row["too"]
        if too not in seen:
            seen.add(too)
            out.append(too)
    return out
