#!/usr/bin/env python3
"""The Wohnung suite generator writes what is checked in.

It runs into a scratch directory here; CI also runs all of them in place and
fails on any difference in the tree (scripts/check_generated.sh).
"""

from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from voice_suite.gen_wohnung import main as write_wohnung  # noqa: E402

DATASETS = ROOT / "tests" / "datasets"


def generate(writer) -> Path:
    """Run a generator into a scratch directory and return that directory."""
    holder = tempfile.TemporaryDirectory()
    unittest.addModuleCleanup(holder.cleanup)
    out = Path(holder.name)
    with contextlib.redirect_stdout(io.StringIO()):
        writer(out)
    return out


def differing(generated: Path, checked_in: Path) -> list[str]:
    """Generated files that are missing from the tree or have other content there."""
    names = sorted(str(path.relative_to(generated)) for path in generated.rglob("*") if path.is_file())
    if not names:
        raise AssertionError("the generator wrote nothing")
    return [
        name
        for name in names
        if not (checked_in / name).is_file() or (checked_in / name).read_bytes() != (generated / name).read_bytes()
    ]


class WohnungSuiteTests(unittest.TestCase):
    def test_generator_writes_the_checked_in_suites(self) -> None:
        generated = generate(write_wohnung)
        self.assertEqual(
            sorted(path.name for path in generated.iterdir()), ["wohnung_en", "wohnung_mittel"]
        )
        self.assertEqual(differing(generated, DATASETS), [])


if __name__ == "__main__":
    unittest.main()
