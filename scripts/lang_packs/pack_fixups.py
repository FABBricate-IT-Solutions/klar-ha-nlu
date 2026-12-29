"""Post-expand fixups so packs pass package 4.4 lint (L-17/L-18/L-19)."""

from __future__ import annotations

import re
from copy import deepcopy

from lang_packs.convo import with_warm_white
from lang_packs.fold import fold_latin
from lang_packs.household_lex import household_for
from lang_packs.native_apply import apply_native, is_script_pack
from lang_packs.native_colors import COLOR_FORMS, COLOR_NAMES, colors_for
from lang_packs.words import table

EN_CHAT_STUBS = frozenset({"mood", "tell", "idea", "why", "weather", "stop", "news"})


def _bare(template: str | None) -> bool:
    if template is None:
        return True
    return not any(ch.isalpha() for ch in re.sub(r"\{\w+\}", "", template))


def _first(words: list[str] | None) -> str:
    for word in words or []:
        if word:
            return word
    return ""


def _dot(text: str) -> str:
    text = (text or "").strip()
    if not text:
        return "."
    if text[-1] in ".?!。？！…؟":
        return text
    return text + "."


def _unique(values: list[str]) -> list[str]:
    seen: set[str] = set()
    out: list[str] = []
    for item in values:
        if item and item not in seen:
            seen.add(item)
            out.append(item)
    return out


def default_colors() -> list[tuple[str, str]]:
    return [(color, color) for color in ("red", "blue", "green", "yellow", "orange", "pink", "black", "white", "purple")]


def _base_colors(core: dict) -> list[tuple[str, str]]:
    existing = list(core.get("colors") or [])
    native = colors_for(core["code"], existing)
    if native is None and is_script_pack(core):
        native = colors_for(core["code"], existing or default_colors())
    return with_warm_white(core["code"], native or existing or default_colors())


def command_color_key(word: str) -> str:
    """Fold a surface the way tokenize does, then drop spaces so a two-word color is one key."""
    return fold_latin(word).replace(" ", "").replace("-", "")


def _reserved_command_words(core: dict) -> set[str]:
    """Folded words that already mean something else, so a color must not reuse them.

    Vietnamese "đỏ" (red) and "độ" (degrees) both fold to "do"; "đen" (black) and
    "đèn" (light) both fold to "den". Those bare forms stay speakable and unused
    as command tokens.
    """
    reserved: set[str] = set()
    speech = core.get("speech") or {}
    status = table("status").get(core["code"], {})
    for value in (
        speech.get("degrees"),
        speech.get("unit_c"),
        speech.get("unit_f"),
        speech.get("light"),
        speech.get("light_suffix"),
        status.get("light"),
        status.get("degrees"),
    ):
        if isinstance(value, str) and value.strip():
            reserved.add(command_color_key(value))
    for word in list((core.get("w") or {}).get("light") or []):
        reserved.add(command_color_key(word))
    reserved.discard("")
    return reserved


def resolve_colors(core: dict) -> list[tuple[str, str]]:
    """The words a command may use for a color, the everyday inflected forms last."""
    base = _base_colors(core)
    known = {word for word, _canon in base}
    rows = base + [(word, canon) for word, canon in COLOR_FORMS.get(core["code"], []) if word not in known]
    reserved = _reserved_command_words(core)
    kept: list[tuple[str, str]] = []
    seen: set[str] = set()
    for word, canon in rows:
        key = command_color_key(word)
        if not key or key in reserved or key in seen:
            continue
        seen.add(key)
        kept.append((word, canon))
    return kept


def color_names(core: dict) -> list[tuple[str, str]]:
    """Canon and the name spoken for it: the locale's own table, else the first word of the lexicon."""
    names = {canon: word for word, canon in reversed(_base_colors(core))}
    return list({**names, **COLOR_NAMES.get(core["code"], {})}.items())


def spoken_color_map(core: dict) -> dict[str, str]:
    """Canon → spoken color for dataset generators (same resolution as expand)."""
    probe = deepcopy(core)
    apply_native(probe)
    spoken = {canon: native for native, canon in reversed(resolve_colors(probe))}
    for canon, name in color_names(probe):
        spoken.setdefault(canon, name)
    return spoken


def merge_household_words(code: str, w: dict) -> list[str]:
    """Copy real clock/weekday/… phrases into words; return greets for chat."""
    lex = household_for(code)
    for key in ("clock", "weekday", "weather", "explain", "teach", "undo", "date", "today"):
        if lex.get(key):
            w[key] = _unique(list(lex[key]) + list(w.get(key) or []))
    return list(lex.get("greet") or [])


def ensure_action_speech(speech: dict, w: dict) -> None:
    open_v = _first(w.get("open"))
    close_v = _first(w.get("close"))
    lock_v = _first(w.get("lock_v")) or _first(w.get("lock"))
    unlock_v = _first(w.get("unlock")) or open_v
    yes = _first(w.get("yes")) or _first(w.get("done")) or "OK"

    if _bare(speech.get("cover_open")) or speech.get("cover_open") == speech.get("cover_close"):
        speech["cover_open"] = _dot(f"{open_v} {{target}}".strip() if open_v else "{target} open")
        speech["cover_close"] = _dot(f"{close_v} {{target}}".strip() if close_v else "{target} closed")
    if _bare(speech.get("lock")) or speech.get("lock") == speech.get("unlock"):
        speech["lock"] = _dot(f"{lock_v} {{target}}".strip() if lock_v else "{target} locked")
        speech["unlock"] = _dot(f"{unlock_v} {{target}}".strip() if unlock_v else "{target} unlocked")
    if _bare(speech.get("done")):
        speech["done"] = _dot(f"{yes}: {{name}}")
    for field in ("light_step_up", "light_step_down"):
        if _bare(speech.get(field)):
            speech[field] = speech.get("turn_on") or _dot("{target}")


def scrub_chat(code: str, chat: dict, w: dict, greets: list[str]) -> None:
    if thanks := household_for(code).get("thanks"):
        chat["thanks"] = list(thanks)
    action_verbs = {
        word
        for kind in ("on", "off", "open", "close", "lock", "unlock")
        for word in (w.get(kind) or [])
    }
    if greets:
        chat["greet"] = [word for word in greets if word not in action_verbs]
    elif chat.get("greet") and set(chat["greet"]) <= action_verbs:
        chat["greet"] = []
    for key in ("identity", "yarn", "open"):
        chat[key] = [word for word in (chat.get(key) or []) if word not in action_verbs]
    for key in ("feeling", "tell", "advice", "world", "open"):
        chat[key] = [word for word in (chat.get(key) or []) if word not in EN_CHAT_STUBS]
    # Parity reject probes need a world cue; reuse a weather phrase head, never EN "weather".
    if not chat.get("world"):
        weather = w.get("weather") or []
        head = (weather[0].split()[0] if weather else "") or (greets[0] if greets else "")
        chat["world"] = [head] if head else []
