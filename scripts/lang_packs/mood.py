"""Mood word classes for generated packs: what closes a sentence as a question.

de and en carry the full classes by hand (negation, tense, time, condition). Every other
pack lists its negation words in the `negation` section of words/ and closes on a question mark, which the engine reads in any script, and on the question
particle of its language listed under `mood`. `requests` are the openings of a polite request,
which stays a command although it ends in a question mark.

Entries are written the way people write them; the emitter folds them like speech.
A phrase is words separated by one space, split where the tokenizer splits.
"""

from __future__ import annotations

from lang_packs.emit_rust import RUST_BANNER, rust_slice
from lang_packs.words import table

MOOD = table("mood")

# Words that forbid an action, written the way people say them. A command that carries one
# changes nothing. Short, frequent forms only: the tokenizer keeps them as whole tokens
# (in Chinese, Japanese, Korean and Thai every character is a token, so a phrase is written
# as the characters in a row, split by a space).
NEGATION = table("negation")


def parent(code: str) -> str:
    return code.split("-")[0]


def regional_mood_rs(lang: dict) -> str:
    """A regional pack is bound together with its parent pack, which brings the word classes.
    Its own file holds the regional words only ("ned" for "nicht")."""
    rows = sorted((name, values) for name, values in (lang.get("mood") or {}).items() if values)
    if not rows:
        return f"""{RUST_BANNER}use crate::lang::mood::MoodWords;

/// The parent pack is bound together with this one and brings its word classes.
pub(super) const MOOD: MoodWords = MoodWords::EMPTY;
"""
    body = "".join(f"    {name}: {rust_slice(values, '    ')},\n" for name, values in rows)
    return f"""{RUST_BANNER}use crate::lang::mood::MoodWords;

/// Regional words only. The parent pack is bound together with this one.
pub(super) const MOOD: MoodWords = MoodWords {{
{body}    ..MoodWords::EMPTY
}};
"""


def mood_rs(lang: dict) -> str:
    code = lang["code"]
    if lang.get("parent"):
        return regional_mood_rs(lang)
    row = MOOD.get(code) or MOOD.get(parent(code)) or {}
    fields = [
        ("negation", NEGATION.get(code) or NEGATION.get(parent(code), [])),
        ("request_frames", row.get("requests", [])),
        ("question_openers", row.get("openers", [])),
        ("question_particles", row.get("particles", [])),
        ("question_endings", row.get("endings", [])),
        ("refers", row.get("refers", [])),
    ]
    body = "".join(f"    {name}: {rust_slice(values, '    ')},\n" for name, values in fields if values)
    if not body:
        return f"""{RUST_BANNER}use crate::lang::mood::MoodWords;

/// No question particle listed: this pack closes on a question mark.
pub(super) const MOOD: MoodWords = MoodWords::EMPTY;
"""
    return f"""{RUST_BANNER}use crate::lang::mood::MoodWords;

pub(super) const MOOD: MoodWords = MoodWords {{
{body}    ..MoodWords::EMPTY
}};
"""
