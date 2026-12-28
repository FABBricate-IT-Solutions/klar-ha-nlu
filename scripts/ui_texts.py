#!/usr/bin/env python3
"""Check the translated texts of the web UI, the setup wizard and the Home Assistant integration.

The JSON files are the source: one file per language, edited by hand.

  web/src/i18n/messages/{code}.json                    English original: web/src/i18n/en.ts
  web/src/i18n/wizard/{code}.json                      English original: web/src/i18n/wizard.ts
  custom_components/klar_nlu/translations/{code}.json  English original: strings.json

Every file must have exactly the keys of the English original and keep its {placeholders}.

`--fix` brings all files in line after the English original changed: it adds new keys with
the English text, removes keys that are gone and copies strings.json to translations/en.json.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
I18N = ROOT / "web" / "src" / "i18n"
HA = ROOT / "custom_components" / "klar_nlu"

PLACEHOLDER = re.compile(r"\{(\w+)\}")
# A top-level `key: "text"` of a TypeScript message object; the text may sit on the next line.
TS_ENTRY = re.compile(r'^  (\w+):\s*(?:"((?:[^"\\]|\\.)*)"|\'((?:[^\'\\]|\\.)*)\'|(\[))', re.M)


def ts_texts(source: str, name: str) -> dict[str, str]:
    """The string entries of `export const {name}`. Lists, such as the wizard's phrases, are left out."""
    body = source.split(f"export const {name}", 1)[1].split("\n}", 1)[0]
    entries = list(TS_ENTRY.finditer(body))
    unread = set(re.findall(r"^  (\w+):", body, re.M)) - {entry[1] for entry in entries}
    if unread:
        raise SystemExit(f"{name}: cannot read {sorted(unread)}; use plain quoted strings")
    texts = {}
    for key, double, single, is_list in (entry.groups() for entry in entries):
        if not is_list:
            text = double if double is not None else single.replace("\\'", "'").replace('"', '\\"')
            texts[key] = json.loads(f'"{text}"')
    return texts


def flatten(tree: dict, prefix: str = "") -> dict[str, str]:
    out: dict[str, str] = {}
    for key, value in tree.items():
        out.update(flatten(value, f"{prefix}{key}.") if isinstance(value, dict) else {f"{prefix}{key}": value})
    return out


def nest(flat: dict[str, str]) -> dict:
    out: dict = {}
    for path, value in flat.items():
        *parents, leaf = path.split(".")
        node = out
        for part in parents:
            node = node.setdefault(part, {})
        node[leaf] = value
    return out


def surfaces() -> list[tuple[Path, dict[str, str]]]:
    """Each translation directory with its English original."""
    return [
        (I18N / "messages", ts_texts((I18N / "en.ts").read_text(encoding="utf-8"), "en")),
        (I18N / "wizard", ts_texts((I18N / "wizard.ts").read_text(encoding="utf-8"), "wizardEn")),
        (HA / "translations", flatten(json.loads((HA / "strings.json").read_text(encoding="utf-8")))),
    ]


def problems(texts: dict[str, str], english: dict[str, str]) -> list[str]:
    found = [f"{key} is missing" for key in english if key not in texts]
    found += [f"{key} is not in the English original" for key in texts if key not in english]
    for key in english.keys() & texts.keys():
        if not isinstance(texts[key], str) or not texts[key].strip():
            found.append(f"{key} is empty")
        elif set(PLACEHOLDER.findall(texts[key])) != set(PLACEHOLDER.findall(english[key])):
            found.append(f"{key} does not keep the placeholders of {english[key]!r}")
    return sorted(found)


def fixed(texts: dict[str, str], english: dict[str, str]) -> dict[str, str]:
    kept = {key: text for key, text in texts.items() if key in english}
    return kept | {key: text for key, text in english.items() if key not in kept}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Check the translated UI texts")
    parser.add_argument("--fix", action="store_true", help="add new keys in English, remove keys that are gone")
    args = parser.parse_args(argv)
    if args.fix:
        (HA / "translations" / "en.json").write_bytes((HA / "strings.json").read_bytes())
    failures = []
    for folder, english in surfaces():
        for path in sorted(folder.glob("*.json")):
            texts = flatten(json.loads(path.read_text(encoding="utf-8")))
            if args.fix and texts.keys() != english.keys():
                texts = fixed(texts, english)
                path.write_text(json.dumps(nest(texts), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
                print("updated", path.relative_to(ROOT))
            failures += [f"{path.relative_to(ROOT)}: {problem}" for problem in problems(texts, english)]
    if (HA / "translations" / "en.json").read_bytes() != (HA / "strings.json").read_bytes():
        failures.append("translations/en.json differs from strings.json")
    if failures:
        print("\n".join(failures), "\n\nNew or removed keys: python3 scripts/ui_texts.py --fix", file=sys.stderr)
        return 1
    print("ui texts ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
