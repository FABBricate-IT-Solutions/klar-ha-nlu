"""Hand reminder sentences to Home Assistant when Klar has no reminder intent.

The voice-reminder package registers ``SetReminder*`` intent scripts on the
default conversation agent. The engine flags reminder turns with
``delegate_default`` on the parse outcome so the integration can hand them over
without reading the utterance itself (ADR 0003).
"""

from __future__ import annotations

from typing import Any

from .passthrough import async_delegate_default_agent, delegation_accepted

_REMINDER_INTENTS = {
    "SetReminderRelative",
    "SetReminderAbsolute",
    "SetReminderDaypart",
    "OpenReminderList",
    "CancelReminder",
    "CancelNextReminder",
    "CancelAllReminders",
}


def keep_parsed_speech_for_reminders(intents: list[Any], speech: str) -> bool:
    """Keep the engine's reminder confirmation instead of generic execute speech."""
    if not speech.strip() or not intents:
        return False
    return all(_is_reminder_intent(item) for item in intents)


def should_delegate(payload: dict[str, Any], intents: list[Any]) -> bool:
    # H-12: SetReminder* is not a Home Assistant intent — always hand the turn over.
    if bool(payload.get("delegate_default")):
        return True
    return any(_is_reminder_intent(item) for item in intents)


async def async_delegate_reminder(hass: Any, user_input: Any) -> Any | None:
    return await async_delegate_default_agent(hass, user_input)


def _is_reminder_intent(item: Any) -> bool:
    if not isinstance(item, dict):
        return False
    return str(item.get("name") or "") in _REMINDER_INTENTS


__all__ = [
    "async_delegate_reminder",
    "delegation_accepted",
    "keep_parsed_speech_for_reminders",
    "should_delegate",
]
