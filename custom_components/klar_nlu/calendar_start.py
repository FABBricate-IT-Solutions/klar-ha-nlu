"""When a calendar event starts, as the engine expects it.

The engine turns the value into words ("tomorrow at 3 PM"). A space instead of the ISO "T"
keeps it readable aloud for an engine older than 2026.12.3, which speaks the value as it is.
"""

from __future__ import annotations

from datetime import date, datetime
from typing import Any
from zoneinfo import ZoneInfo


def _zone(hass: Any) -> ZoneInfo:
    name = str(getattr(getattr(hass, "config", None), "time_zone", None) or "UTC")
    try:
        return ZoneInfo(name)
    except Exception:  # noqa: BLE001
        return ZoneInfo("UTC")


def _parsed(event: dict[str, Any]) -> datetime | date | None:
    raw = event.get("start") or event.get("start_date_time") or event.get("start_date")
    if isinstance(raw, dict):
        raw = raw.get("dateTime") or raw.get("date")
    if isinstance(raw, (datetime, date)):
        return raw
    text = str(raw or "").strip()
    # datetime.fromisoformat also accepts a bare date and returns midnight. That made
    # all-day events speak "12 AM" instead of "all day" (#508).
    timed = "T" in text or " " in text
    try:
        return datetime.fromisoformat(text) if timed else date.fromisoformat(text)
    except ValueError:
        return None


def spoken_value(start: datetime | date, all_day: bool, hass: Any) -> str:
    """Local time: a bare date for an all-day event, otherwise date and time to the minute."""
    if isinstance(start, datetime):
        zone = _zone(hass)
        start = start.astimezone(zone) if start.tzinfo else start.replace(tzinfo=zone)
        if not all_day:
            return start.strftime("%Y-%m-%d %H:%M")
        start = start.date()
    return start.isoformat()


def event_start(event: dict[str, Any], hass: Any) -> str:
    """Only a date without a time is an all-day event (H-07). Empty when there is no readable start."""
    start = _parsed(event)
    return "" if start is None else spoken_value(start, not isinstance(start, datetime), hass)
