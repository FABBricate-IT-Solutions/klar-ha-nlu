"""Tests for preserving parsed reminder speech."""
import ast
import unittest
from collections.abc import Callable
from pathlib import Path
from typing import cast

SOURCE = Path(__file__).resolve().parents[1] / "reminders.py"
TREE = ast.parse(SOURCE.read_text())
NAMESPACE = {"Any": object}
WANTED = {"_REMINDER_INTENTS", "keep_parsed_speech_for_reminders", "_is_reminder_intent"}
FUTURE = ast.ImportFrom(module="__future__", names=[ast.alias(name="annotations")], level=0)
for node in TREE.body:
    name = getattr(node, "name", None)
    targets = getattr(node, "targets", [])
    assigned = targets[0].id if targets and isinstance(targets[0], ast.Name) else None
    if name in WANTED or assigned in WANTED:
        module = ast.fix_missing_locations(ast.Module(body=[FUTURE, node], type_ignores=[]))
        exec(compile(module, str(SOURCE), "exec"), NAMESPACE)
def keep_parsed_speech_for_reminders(intents: list, speech: str) -> bool:
    fn = cast(Callable[..., bool], NAMESPACE["keep_parsed_speech_for_reminders"])
    return fn(intents, speech)


class ReminderSpeechTests(unittest.TestCase):
    def test_keeps_engine_speech_for_reminder_intent(self):
        intents = [{"name": "SetReminderRelative", "slots": []}]
        self.assertTrue(keep_parsed_speech_for_reminders(intents, "Reminder: take my medicine."))

    def test_does_not_keep_when_engine_speech_missing(self):
        intents = [{"name": "SetReminderRelative", "slots": []}]
        self.assertFalse(keep_parsed_speech_for_reminders(intents, ""))

    def test_does_not_keep_for_non_reminder_intent(self):
        intents = [{"name": "HassTurnOn", "slots": []}]
        self.assertFalse(keep_parsed_speech_for_reminders(intents, "Done."))


if __name__ == "__main__":
    unittest.main()
