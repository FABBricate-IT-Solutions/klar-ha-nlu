"""Except words, floor words, and extra family-home rooms for Assist packs.

FAMILY aliases ({bed}2, {entry}gang, {family}ess) belong in
tests/datasets/parity/rooms.yaml via scripts/parity/generate.py.
pack_extras() only copies spoken laundry/entry/except words into compiled packs.
"""

from __future__ import annotations

from lang_packs.convo import pack_words
from lang_packs.household_lex import household_for
from lang_packs.words import table

EXCEPT = table("except")
FLOORS = table("floors")
FAMILY = table("rooms")
THINGS = table("things")
APPLIANCES = table("appliances")
DOCK = table("dock")  # return and home words of the vacuum
PLAY = table("play")  # media words, never the light-on verb


def except_words(code: str) -> list[str]:
    return list(EXCEPT.get(code, []))


def floors(code: str) -> dict[str, list[str]]:
    row = FLOORS.get(code, {"upper": ["upper"], "ground": ["ground"]})
    return {level: list(words) for level, words in row.items()}


def pack_extras(code: str) -> dict[str, list[str]]:
    extra: dict[str, list[str]] = {}
    words = except_words(code)
    if words:
        extra["except"] = words
    family = FAMILY.get(code)
    if family:
        extra["laundry"] = list(family["laundry"])
        extra["entry"] = list(family["entryway"])
    for key, value in household_for(code).items():
        if key == "greet":
            continue
        if isinstance(value, list):
            extra[key] = list(dict.fromkeys(list(value) + list(extra.get(key) or [])))
        else:
            extra[key] = value
    if things := THINGS.get(code):
        for key in ("island", "ceiling", "globe", "bedside", "device"):
            extra.setdefault(key, [things[key]])
        extra.setdefault("named", [things["globe"]])
        extra.setdefault("scenes", [things["film"]])
        extra.setdefault("good_night", [things["night"]])
        extra.setdefault("leaving", [things["leave"]])
        extra.setdefault("switch", [things["device"]])
        if machines := APPLIANCES.get(code):
            for key in ("washer", "dishwasher", "tv"):
                extra.setdefault(key, [machines[key]])
            extra.setdefault("dryer", [machines.get("dryer", "dryer")])
            named = [things["globe"], machines["washer"], machines["dishwasher"], machines["tv"]]
            extra["named"] = list(dict.fromkeys(extra.get("named", []) + named))
    for key, rows in (("dock", DOCK), ("play", PLAY)):
        if words := rows.get(code):
            extra.setdefault(key, list(words))
    for key, words in pack_words(code).items():
        extra.setdefault(key, words)
    return extra
