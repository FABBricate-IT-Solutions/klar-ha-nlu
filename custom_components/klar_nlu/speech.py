"""Personality wrap at Assist finish. Post-execute templates live in the engine."""

from __future__ import annotations

try:
    from .clock_speech import finish_clock_speech, strip_clock_seconds
except ImportError:
    from clock_speech import finish_clock_speech, strip_clock_seconds
try:
    from .speech_locale import SPEECH_PACKS
except ImportError:
    try:
        from speech_locale import SPEECH_PACKS
    except ImportError:
        SPEECH_PACKS = {}

_WRAP = 0


def _locale(pack: str) -> dict:
    return SPEECH_PACKS.get(pack) or SPEECH_PACKS.get("en") or {}


def _variants(personality: str, pack: str) -> list[str]:
    if personality in {"", "default", "custom"}:
        return []
    variants = list((_locale(pack).get("personality") or {}).get(personality) or [])
    if not variants:
        variants = list((_locale("en").get("personality") or {}).get(personality) or [])
    return variants


def _all_variants(pack: str) -> list[str]:
    table = _locale(pack).get("personality") or _locale("en").get("personality") or {}
    return [str(x) for items in table.values() if isinstance(items, list) for x in items if x]


def _matching_prefix(speech: str, variants: list[str]) -> str | None:
    for variant in variants:
        stem = variant.strip()
        if stem and speech.startswith(stem):
            return variant
    return None


def carry_personality_prefix(source_speech: str, target_speech: str, personality: str, pack: str) -> str:
    """Keep the exact personality prefix chosen by the engine parse (including per-speaker profile personality) so TTS matches the journal."""
    if not target_speech or not source_speech:
        return target_speech
    variants = _variants(personality, pack) or _all_variants(pack)
    if not variants or _matching_prefix(target_speech, variants) is not None:
        return target_speech
    chosen = _matching_prefix(source_speech, variants)
    if chosen:
        return f"{chosen}{target_speech}"
    return target_speech


def style(speech: str, personality: str, pack: str) -> str:
    global _WRAP
    variants = _variants(personality, pack)
    if not variants or _matching_prefix(speech, variants) is not None:
        return speech
    _WRAP += 1
    prefix = variants[(hash(speech) + _WRAP) % len(variants)]
    if not prefix:
        return speech
    return f"{prefix}{speech}"


__all__ = ["carry_personality_prefix", "finish_clock_speech", "strip_clock_seconds", "style"]
