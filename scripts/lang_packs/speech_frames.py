"""Post-execute speech frames that used to live as DE/EN branches in the engine.

Filled for every generated locale after speech_slots. de/en are handwritten.
"""

from __future__ import annotations

from lang_packs.native_apply import is_script_pack
from lang_packs.words import table

_EMPTY = table("empty_place")
# Words of the room status, one row per locale: on/off, light, presence, units, device states.
_STATUS = table("status")
# Whole sentences per locale. Colon forms avoid case and gender errors around names.
_SENTENCES = table("sentences")
# When a calendar event starts: today, tomorrow, all day, and the time of day.
_CALENDAR = table("calendar_times")
_TRADITIONAL = str.maketrans(
    "设为灯盏开关华没传处这闭调队户门动烟雾报状个",
    "設為燈盞開關華沒傳處這閉調隊戶門動煙霧報狀個",
)

# HA state → spoken. Locales may overlay; missing keys fall through to the raw HA token.
_STATES = {code: row["states"] for code, row in table("frames").items() if "states" in row}

_KIND = {code: tuple(row["sensors"]) for code, row in table("frames").items() if "sensors" in row}

_FRAMES = {code: row["sentences"] for code, row in table("frames").items() if "sentences" in row}

# Regional / sibling aliases → base frame table.
_ALIAS = {
    "de-AT": "de", "de-CH": "de", "en-GB": "en", "pt-BR": "pt",
    "zh-TW": "zh-CN", "zh-HK": "zh-CN", "pt": "es", "ca": "es", "gl": "es",
    "sv": "en", "da": "en", "nb": "en", "fi": "en", "af": "en",
    "cs": "en", "sk": "en", "pl": "en", "hu": "en", "hr": "en", "sl": "en",
    "ro": "en", "tr": "en", "id": "en", "ms": "en", "sw": "en", "vi": "en",
    "cy": "en", "et": "en", "eu": "en", "ga": "en", "is": "en", "lb": "de",
    "kw": "en", "lt": "en", "lv": "en", "bg": "en", "el": "en", "sr": "en",
    "sr-Latn": "en", "uk": "en", "fa": "ar", "ur": "ar", "th": "en",
    "bn": "hi", "gu": "hi", "kn": "hi", "ml": "hi", "mr": "hi",
    "ta": "hi", "te": "hi", "pa": "hi", "ne": "hi", "hy": "en", "ka": "en", "mn": "en",
}


def _base(code: str) -> str:
    if code in _FRAMES:
        return code
    return _ALIAS.get(code, "en")


def _states_for(code: str) -> list[tuple[str, str]]:
    """Own table first, then the locale's status words, then the base table."""
    row = _STATUS.get(code) or {}
    words = {"on": row.get("on"), "off": row.get("off"), **(row.get("states") or {})}
    native = {key: word for key, word in words.items() if word}
    own = dict(_STATES.get(code) or {})
    base = dict(_STATES.get(_base(code)) or _STATES["en"])
    return list({**base, **native, **own}.items())


def _kinds(code: str) -> tuple[str, str, str, str]:
    row = _SENTENCES.get(code)
    if row:
        return row["kind_window"], row["kind_door"], row["kind_motion"], row["kind_smoke"]
    if code in {"zh-TW", "zh-HK"}:
        window, door, motion, smoke = (kind.translate(_TRADITIONAL) for kind in _KIND["zh-CN"])
        return window, door, motion, smoke
    if code in _KIND:
        return _KIND[code]
    base = _base(code)
    return _KIND.get(base, _KIND["en"])


def _frames(code: str) -> dict:
    base = _base(code)
    frames = {**_FRAMES.get(base, _FRAMES["en"]), **_SENTENCES.get(code, {})}
    if code in {"zh-TW", "zh-HK"}:
        return {key: text.translate(_TRADITIONAL) for key, text in frames.items()}
    return frames


def apply_speech_frames(code: str, speech: dict, core: dict) -> dict:
    """Fill pack-owned post-execute frames. Never leaves DE/EN engine branches as the source."""
    frames = _frames(code)
    window, door, motion, smoke = _kinds(code)
    status = _STATUS.get(code) or {}
    light = (speech.get("light_noun")
             or status.get("light")
             or ((core.get("w") or {}).get("light") or [None])[0]
             or frames["light_noun"])
    out = {
        "entity_state": frames["entity_state"],
        "is_on": frames.get("is_on"),
        "is_off": frames.get("is_off"),
        "climate_at": frames["climate_at"],
        "temp_reading": frames["temp_reading"],
        "light_noun": light,
        "lights_on": frames["lights_on"],
        "lights_off": frames["lights_off"],
        "unit_c": status.get("degrees") or frames["unit_c"],
        "lux": status.get("lux") or "{n} lux",
        "unit_f": frames["unit_f"],
        "reminder": frames["reminder"],
        "presence_yes": status.get("present") or frames["presence_yes"],
        "presence_no": status.get("absent") or frames["presence_no"],
        "list_none_found": frames["list_none_found"],
        "list_none_state": frames["list_none_state"],
        "list_state": frames["list_state"],
        "list_all": frames.get("list_all") or f"{{kind}}: {{names}}.",
        "kind_window": window,
        "kind_door": door,
        "kind_motion": motion,
        "kind_smoke": smoke,
        "state_open": frames["state_open"],
        "state_closed": frames["state_closed"],
        "media_volume_set": frames["media_volume_set"],
        "media_volume_up": frames["media_volume_up"],
        "media_volume_down": frames["media_volume_down"],
        "media_volume_query": frames["media_volume_query"],
        "media_playing": frames["media_playing"],
        "media_playing_by": frames["media_playing_by"],
        "queue_empty": frames["queue_empty"],
        "empty_place": _EMPTY.get(code) or _EMPTY.get(code.split("-")[0]) or frames.get("empty_place") or "—",
        "states": _states_for(code),
        **{f"calendar_{key}": words for key, words in _CALENDAR[code].items()},
    }
    # Prefer climate_set with {unit} when the locale already has a natural set line.
    climate = speech.get("climate_set") or ""
    if "{n}" in climate and "{unit}" not in climate:
        for old in (" degrees", " Degrees", " Grad", " degres", " grados", " gradi", " grader", "度", "도"):
            if old in climate:
                speech["climate_set"] = climate.replace(old, " {unit}").replace("  {unit}", " {unit}")
                break
        else:
            if climate.endswith("."):
                speech["climate_set"] = climate[:-1] + " {unit}."
            else:
                speech["climate_set"] = climate + " {unit}"
    for key, value in out.items():
        if key == "states":
            speech[key] = value
            continue
        if not speech.get(key):
            speech[key] = value
    if is_script_pack(core):
        # Script packs must not keep English frame leftovers for these keys.
        for key in ("entity_state", "climate_at", "reminder", "queue_empty",
                    "media_playing", "media_playing_by", "media_volume_set", "media_volume_query",
                    "list_none_found", "list_none_state", "list_state", "lights_on", "lights_off"):
            val = speech.get(key) or ""
            if _ascii_heavy(val) and key in out:
                speech[key] = out[key]
    return speech


def _ascii_heavy(text: str) -> bool:
    letters = [ch for ch in text if ch.isalpha()]
    if not letters:
        return False
    return all(ord(ch) < 128 for ch in letters) and any(word in text.lower() for word in (
        " is ", "the ", "volume", "playing", "queue", "reminder", "lights", "degrees", "open", "closed",
    ))
