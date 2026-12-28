"""Timer cancel and decrease verbs, how-long prompts, and media fillers for generated packs.

de/en stay handwritten. Decrease words must not collide with Dim (fr moins).
"""

from __future__ import annotations

from lang_packs.words import table

TIMER = table("timer")
EN_UNITS = {
    "hours": ["hour", "hours", "hrs"],
    "minutes": ["minute", "minutes", "min", "mins"],
    "seconds": ["second", "seconds", "sec", "secs"],
}


def apply_to_words(code: str, words: dict) -> None:
    row = TIMER.get(code, {})
    words.setdefault("decrease", list(row.get("decrease") or ["minus"]))
    # Other names and the forms a sentence needs: Swedish "avbryt timern", Turkish "zamanlayıcıyı iptal et".
    words["timer"] = [*words["timer"], *row.get("nouns", [])]
    words.setdefault("timer_cancel", list(row.get("cancel") or []))
    for unit, names in (row.get("units") or EN_UNITS).items():
        if not words.get(unit):
            words[unit] = list(names)
    if music := row.get("music"):
        words.setdefault("music", list(music))


def how_long(code: str) -> str:
    for name in (code, code.split("-", 1)[0]):
        if line := TIMER.get(name, {}).get("how_long"):
            return line
    return "How long?"
