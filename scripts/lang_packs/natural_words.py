"""Everyday words the first lexicon pass missed, found by the natural gold sentences.

`tests/datasets/gold/{code}.yaml` holds hand-written sentences. Where one of them made a
pack do something dangerous (play a search for "pause the music", turn a light off for
"close the blinds", set a light to 2 % for "bujha do"), the missing everyday word is added
to the `everyday` section of words/ instead of loosening the gold. Words are merged into the pack's own lists; they are
folded and de-duplicated like every other lexicon word.
"""

from __future__ import annotations

from lang_packs.words import table

NATURAL_WORDS = table("everyday")


def merge_natural_words(code: str, w: dict) -> None:
    for key, words in NATURAL_WORDS.get(code, {}).items():
        # `lock_v` replaces the lock nouns as lock verbs once present, so start from them.
        base = w.get("lock_v") or w.get("lock") if key == "lock_v" else w.get(key)
        merged = list(base or [])
        for word in words:
            if word not in merged:
                merged.append(word)
        w[key] = merged
