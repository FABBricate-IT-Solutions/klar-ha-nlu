"""Calendar nouns, query, create, delete and move cues, when-words, and spoken lines per pack.

Every Assist code has its own words. extras.py must not be the only source for CJK, MENA
and Indic packs.
"""

from __future__ import annotations

from lang_packs.words import table

CALENDAR = table("calendar")


def calendar_for(code: str) -> dict:
    return CALENDAR.get(code) or CALENDAR["en"]
