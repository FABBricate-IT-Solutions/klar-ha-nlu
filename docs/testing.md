# Tests

[Deutsch](testing.md) · [English](en/testing.md)

```bash
cargo fmt --check
cargo check
cargo nextest run --locked
cargo build --release
```

CI nutzt [cargo-nextest](https://nexte.st/) (`cargo nextest run --locked --profile ci`): jeder Test läuft im eigenen Prozess, Scheduling über alle Kerne. Nur nextest — nie `cargo test`, nie `--test-threads` oder andere Thread-Deckel.

## Suiten

| Test | Datensatz | Schwelle |
|------|-----------|----------|
| `tests/integration/german.rs` / `german_except.rs` / `german_tags.rs` | feste Einzelsätze | alle grün |
| `suite_deutsch` | `tests/datasets/wohnung_mittel` inkl. `assist/` | ≥ 95 %, Ziel 100 % |
| `suite_wohnung_live_assist` | `tests/datasets/wohnung_live/assist` gegen `wohnung_live.json` | alle grün |
| `suite_english_smoke` | `tests/datasets/wohnung_en` | ≥ 99 %, Ziel 100 % |
| `suite_deutsch_familienhaus` | `tests/datasets/familienhaus_de` | ≥ 99,5 %, Ziel 100 % |
| `suite_english_family_home` | `tests/datasets/family_home_en` | ≥ 99,5 %, Ziel 100 % |
| `suite_m0_exact_*` / `suite_m2_floors_*` | `m0_exact` / `m2_floors` | `fail == 0` |
| `suite_conversation_german` / `suite_conversation_english` | `wohnung_*/conversation/` (handgeschrieben, Live-Review) | `fail == 0` |
| `compiled_assist_packs_execute_home_commands` | 2 Smokes je kompilierter Locale, inkl. de/en | alle grün (PR-CI) |
| `tests/benchmark.rs` (`klar eval full-bench`) | Reiner Rust-Benchmark über alle 67 kompilierten Sprachen (3-Etagen-/18-Zimmer-/65+-Entity-Referenzhaus, 22 NLU-Kategorien inkl. Gold-Sätze & Sprachqualität) | **67/67 Sprachen 100,00 %** (`fail == 0`, 0 Soft-Waiver, ~1 s in Nextest, läuft auf jedem PR) |
| `parity_*` + `voice_suite` | Wohn+Familie+m0+m2+Conversation-Overlays je Locale | Job `dataset-suites` läuft auf jedem PR: eigene Suites (`wohnung_*`, `parity_own_*`, `tests/benchmark.rs`), `fail == 0` bzw. Obergrenze in `tests/fixtures/suite_bounds.yaml`. Volle `parity_*`-Rubrik: Profil `ci` auf `main` und wöchentlich `language-parity.yml`, dort auch `parity_conversation_*` (`#[ignore]`, `--run-ignored all`) |
| `tests/integration/contract.rs` | V2-`ParseOutcome` | alle grün |
| `tests/integration/policy.rs` | Confirm/OOD/Multi-Intent | alle grün |
| `tests/integration/eval.rs` held-out | `m7_heldout` EN/DE, je ≥ 500 In-Domain-Sätze (generierter Teil: `scripts/eval_heldout/generate.py`) | Intent-F1 ≥ 0,98, Slot-F1 ≥ 0,99, Pairing ≥ 0,97, ASR ≥ 0,92, Clarify-P ≥ 0,95, Out-of-Domain ohne Reject oder Chat ≤ 1 %, abgelehnte In-Domain-Sätze ≤ 2 %, Handlung auf Out-of-Domain = 0, Tippfehler-Erholung ≥ 70 % |
| `tests/integration/privacy.rs` / `tests/integration/migrate.rs` | Bundle-Redaktion, V1-Import | alle grün |

Nur die Voice-Suite:

```bash
cargo nextest run --locked -E 'test(/german|voice_suite/)'
```

Fehlschläge landen unter `target/suite_fails_family_home_en.txt` und `target/suite_fails_familienhaus_de.txt`.

## Vertrag für Voice-Fälle

Bestehende generierte Fälle mit `conditions` bleiben unterstützt. Sie nutzen
weiter den bisherigen semantischen Matcher, damit Generatoren nicht auf einmal
umgestellt werden müssen. Jeder Fall muss genau einen nichtleeren Oracle-Modus
wählen: Legacy-`conditions` oder den exakten Vertrag. Beides zusammen ist
unzulässig. Neue Fälle für Dependency-Gates verwenden das NLU-spezifische Feld
`nlu_expect`:

```yaml
- name: kitchen_then_dining
  setup:
    - {entity_id: light.kitchen, state: "off"}
  world_expect:
    - {entity_id: light.kitchen, state: "on"}
  sentences:
    - Turn on the kitchen and dining lights
  nlu_expect:
    intents:
      - intent: HassTurnOn
        slots: {area: kitchen, domain: light}
      - intent: HassTurnOn
        slots: {area: dining, domain: light}
    reject: false
    clarify: false
```

Die Intent-Liste wird in der angegebenen Reihenfolge verglichen. Jeder
Intent-Name und seine vollständige Slot-Map müssen passen; zusätzliche,
fehlende oder falsch zugeordnete Slots schlagen fehl. `reject` und `clarify`
sind explizite Felder innerhalb von `nlu_expect`. Ablehnung bedeutet
`ParseDecision::Reject` — keine Intents, keine Rückfrage und kein Chat. Die eingecheckten `m0_exact`-Datensätze frieren
repräsentative DE/EN-Ergebnisse für Multi-Intent, Timer, Listen, Rückfragen,
Ablehnung und Zustands-Follow-ups ein.

`setup` beschreibt simulierten Home-Assistant-Zustand, nicht
NLU-Konversationshistorie. Der Harness bewahrt unterstützte Entity-Attribute,
Einkaufslisten- und Todo-Einträge in einer getrennten Testwelt auf, wendet
ausgegebene Intents darauf an und prüft optionale `world_expect`-Endzustände.
Die aktuelle Parser-API verarbeitet keinen HA-Zustand; deshalb wird Setup nie
in `Session` eingefügt. Nur vorherige Sätze des Falls erzeugen NLU-Kontext.

Die exakte Testwelt simuliert Entity-An/Aus/Toggle, Medien-Pause/Fortsetzen,
Stumm/Laut, absolute Zustands-Slots, relative Lautstärkerichtung,
Timer-Start/Fortsetzen/Pause/Abbruch/Daueränderungen sowie Hinzufügen/Erledigen
für Todo-Listen, dedizierte Einkaufslisten-Intents und
`name: shopping_list`. Timer-Fortsetzen ohne Dauer bewahrt die Setup-Dauer;
relative Lautstärke zeichnet `volume_step` ausschließlich als `up` oder `down`
auf; andere oder erfundene Zahlenwerte sind ungültig. Das Erledigen eines Listeneintrags setzt voraus, dass der Eintrag im
Setup oder einem vorherigen Turn existiert. Benannte Todo-Listen binden nur
über sichtbare, eindeutige HomeGraph-Namen, Aliase oder Labels; nicht
zugeordnete generische Einkaufslisten-Sätze bleiben `name: shopping_list`.
Query-Intents sind nur lesend. Das ist Assertion-Infrastruktur, kein
Home-Assistant-Emulator: Ein vom Modell nicht unterstützter Übergang lässt
jeden Fall mit `world_expect` fehlschlagen, statt still nichts zu tun.
Unbekannte, ziellose, verschachtelte, Oracle-lose oder gemischte
Legacy-/Exact-Setup-/Schema-Einträge scheitern beim Laden der Suite und können
nicht von Prozent-Schwellen verdeckt werden. Dedizierte englische und deutsche
`m0_exact`-Tests verlangen zusätzlich `stats.fail == 0`.

## Sätze erzeugen

```bash
python3 scripts/gen_voice_suite.py      # wohnung_mittel + wohnung_en
python3 scripts/voice_suite/gen_family_de.py  # familienhaus_de aus family_home_en
```

`scripts/gen_voice_suite.py` ruft die Wohnungsgeneratoren unter `scripts/voice_suite/wohnung/` auf. `de_assist.py` schreibt die per Assist (`conversation.process` auf `conversation.klar_nlu`) geprüften Sätze nach `wohnung_mittel/assist` und `wohnung_live/assist`. `scripts/voice_suite/gen_family_de.py` übersetzt `family_home_en` nach `familienhaus_de` inklusive `home_config.yaml`. Neu erzeugen überschreibt die jeweiligen Fixture-Dateien.

Conversation-YAML unter `wohnung_mittel/conversation/` und `wohnung_en/conversation/` bleibt handgeschrieben (Live-Review). Andere Locales bekommen Overlays aus `scripts/parity/conversation.py` via `python3 scripts/parity/generate.py` (auch/too-Form, nicht zweiter Vollbefehl).

## Worauf die Suiten achten

- Gerät vs. Area (`Licht im Wohnzimmer` bleibt oft Area, `Wohnzimmerlampe` bindet ein Gerät)
- Follow-ups (`mach sie aus`)
- Clarify bei mehreren Leuchten
- Cover vs. Schloss vs. Garagentor
- Timer und Listen dürfen Licht nicht schlucken
- `ein` ist kein Zahlenwert 1
- Natürliche Mundart (außer, lichte, Schlafzimmern, Wohn und Esszimmer) — neue Variante nach `scripts/gen_voice_suite.py`, nicht nur als Rust-Assert
- Jede neue Variante in **Deutsch und Englisch** (Wohnung + Familienhaus)

Eine Änderung an `src/lang/packs/de/` oder `src/lang/packs/en/` ohne Suite-Lauf in beiden Sprachen ist unvollständig. Die Listen sind die Tests.

Bei Änderungen an `src/parse/action.rs`, `src/parse/resolve/`, `src/parse/slots.rs` oder `src/home/roles.rs` immer Wohnung und Familienhaus laufen lassen. Diese Module beeinflussen mehrere Domänen und Sprachen gleichzeitig.

## Dokumentations-Drift

Nach Strukturänderungen alte Pfade suchen:

```bash
rg 'src/(parse\.rs|web\.rs|wyoming\.rs|lexicon\.rs|numbers\.rs)|parse_help|home_policy' docs README.md README.de.md
```

Wenn eine Generatorstruktur geändert wird, zuerst `docs/testing.md` und `docs/en/testing.md` anpassen.

## Home-Assistant-Helfer

Stdlib-Tests, ohne installiertes Home Assistant:

```bash
python3 tests/ha/test_refine.py
python3 tests/ha/test_speech.py
python3 tests/ha/test_session.py
python3 tests/ha/test_fallback.py
```

`test_refine.py` hält die Prompts pro Persönlichkeit, die Zahlen-/Faktenwachen und dass Sprechformel und Refine-Stimme zusammenpassen.

## Release-Gates

```bash
cargo nextest run --locked -E 'test(/held_out|privacy|migrate|policy|contract|semantic/)'
cargo run --quiet -- lang validate packs
cargo run --quiet -- eval bench --repeat 8
klar eval gate          # volle Scorecard, Exit 1 unter den Schwellen; CI stempelt den Commit (KLAR_COMMIT_SHA)
klar migrate import --from /data/klar_nlu.json
```

CI-Job `build` kompiliert die `x86_64-unknown-linux-musl`-Binaries und das Nextest-Archiv einmal (`--cargo-profile gate`). `test`, `dataset-suites` und `request-budget` laufen direkt aus diesem Archiv per `cargo nextest run --archive-file`; `web-smoke`, `benchmark` und `release-targets` (amd64) nutzen dasselbe `klar`-Binary. Job `build-arm64` baut nur das `aarch64-unknown-linux-musl`-`klar`-Binary für den arm64-Container-Smoke und Trivy-Scan (ohne volle Regression auf arm64). Releases (`build.yml`) bauen weiter frisch für `x86_64` und `aarch64` mit `--release`. `release-gates` bleibt als Pflicht-Check, die Pack-Validierung und der Bench stecken in `tests/integration/language.rs` bzw. `tests/integration/eval.rs`. Engine und `custom_components/klar_nlu` gehören in denselben Cut: die Integration spricht nur `POST /api/v2/parse`.
