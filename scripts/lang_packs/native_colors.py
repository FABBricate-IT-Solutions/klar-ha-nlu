"""Native color words for non-Latin packs (package 4.4 / L-15).

English color keys are fine as the *canonical* second tuple element. Script packs
must not speak bare English. A Latin locale keeps an English spelling when that
spelling is the locale word and no native alternative is listed.
"""

from __future__ import annotations

from lang_packs.words import table, tuples

EN_COLOR_WORDS = frozenset(
    {
        "red",
        "blue",
        "green",
        "yellow",
        "orange",
        "pink",
        "black",
        "white",
        "purple",
        "brown",
        "cyan",
        "magenta",
        "gray",
        "grey",
    }
)

# code -> [(spoken, canon), ...]
NATIVE = {code: tuples(rows) for code, rows in table("colors").items()}

# canon -> the name spoken in a reply, with its accents (the lexicon words are folded)
COLOR_NAMES = table("color_names")

# further (spoken, canon) words a command may use, such as inflected forms
COLOR_FORMS = {code: tuples(rows) for code, rows in table("color_forms").items()}


def drop_english_spoken(colors: list[tuple[str, str]]) -> list[tuple[str, str]]:
    """Drop an English spelling only when the lexicon already has a native word.

    French, Danish, and Swedish say "orange", and Danish also says "pink". Those
    are the locale words, not leftover English keys.
    """
    native_canons = {canon for word, canon in colors if word.casefold() not in EN_COLOR_WORDS}
    kept: list[tuple[str, str]] = []
    for word, canon in colors:
        if word.casefold() in EN_COLOR_WORDS and canon in native_canons:
            continue
        kept.append((word, canon))
    return kept


def colors_for(code: str, existing: list[tuple[str, str]] | None) -> list[tuple[str, str]] | None:
    """Prefer an explicit native table; otherwise strip English spoken keys."""
    if code in NATIVE:
        return list(NATIVE[code])
    if not existing:
        return None
    cleaned = drop_english_spoken(existing)
    return cleaned or None
