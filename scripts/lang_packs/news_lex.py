"""News briefing words and spoken lines for generated Assist packs.

de and en stay hand-written. Every other pack code must be here so the
generator cannot fall back to an off-verb or the "I did not understand" line.
Word lists are folded the way speech is tokenized. The three spoken lines keep
their accents, since a voice reads them out.
"""

from __future__ import annotations

from lang_packs.news_flow import FLOW, weak_status
from lang_packs.words import table

NEWS = table("news")


def apply_news(code: str, chat: dict) -> None:
    row = NEWS.get(code)
    flow = FLOW.get(code)
    if row is None or flow is None:
        raise KeyError(f"news lexicon missing for {code}")
    chat["news"] = {
        "words": list(row["news"]) + list(flow["news"]),
        "dismiss": row["news_dismiss"],
        "intro": row["news_intro"],
        "nudge": row["news_nudge"],
        "done": row["news_done"],
        "follow": flow["follow"],
        "story": flow["story"],
        "about": flow["about"],
        "about_after": flow["about_after"],
        "topics": flow["topics"],
        "glue": flow["glue"],
        "open": bool(flow.get("open")),
    }


def news_glue(news: dict, status: list[str]) -> list[str]:
    return list(news["glue"]) + weak_status(status)
