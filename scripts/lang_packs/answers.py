"""Words that answer an open question in a generated pack.

Yes is the pack's own yes list. No is the `no` word of the
locale. Cancel phrases and the wording of the confirmation question are not
derived: a list nobody checked stays empty and the open question expires instead.
"""

from __future__ import annotations

from lang_packs.fold import fold_latin
from lang_packs.words import table

_NO = table("no")


def answers_for(code: str, words: dict) -> dict:
    no = fold_latin(_NO.get(code) or _NO.get(code.split("-")[0]) or "").strip()
    yes = [word for word in words.get("yes", []) if word]
    return {"yes": yes, "no": [no] if no and no not in yes else [], "cancel": []}
