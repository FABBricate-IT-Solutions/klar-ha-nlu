"""Words that answer an open question in a generated pack.

Yes is the pack's own yes list. No is the `no` word of the locale. Cancel is what cancels
a timer ("annule", "annuler"), minus every word that also switches or closes something:
"off" may answer "what should I do with the lamp?". The wording of the confirmation
question is not derived.
"""

from __future__ import annotations

from lang_packs.fold import fold_latin
from lang_packs.words import table

_NO = table("no")
_TIMER = table("timer")
# Lists whose words are commands of their own, so they never mean "forget it".
_COMMANDS = ("on", "off", "open", "close", "close_also", "yes")


def answers_for(code: str, words: dict) -> dict:
    no = fold_latin(_NO.get(code) or _NO.get(code.split("-")[0]) or "").strip()
    yes = [word for word in words.get("yes", []) if word]
    taken = {fold_latin(word) for key in _COMMANDS for word in words.get(key) or []}
    cancel = [word for word in _TIMER.get(code, {}).get("cancel") or [] if fold_latin(word) not in taken]
    return {"yes": yes, "no": [no] if no and no not in yes else [], "cancel": cancel}
