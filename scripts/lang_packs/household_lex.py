"""Real household and chat trigger phrases (package 4.4 / L-17, L-22).

Phrases are never built from on/off/set verbs. Empty means the pack must not
claim that skill; clock and weather stay required by check_lang_packs.
"""

from __future__ import annotations

from lang_packs.words import table

_HOUSEHOLD = table("household")


def household_for(code: str) -> dict:
    """A regional pack without its own row uses the row of its language."""
    return dict(_HOUSEHOLD.get(code) or _HOUSEHOLD.get(code.split("-")[0]) or {})
