# Benchmark: Klar NLU gegen Home Assistant Assist

[Deutsch](benchmark-assist.md) · [English](en/benchmark-assist.md)

Klar NLU existiert, weil der eingebaute Assist-Agent (`conversation.home_assistant`, HassIL-Templates) auf denselben Haus-Sätzen oft nicht reicht: mehrere Klauseln, Nachfragen, Timer, freie Formulierungen, gemischte Aliase. Dieser Vergleich misst das.

Die erste veröffentlichte Runde ist **Deutsch und Englisch** (19. August 2026). Weitere Sprachen folgen auf denselben Suiten (`full_home`, Parity, Assist-Smokes).

## Ergebnis

Gleiche Oracles wie in [tests](testing.md), gleicher Home-Graph je Suite. Assist erkennt nur (HassIL) — **kein** `conversation.process`, keine echten Geräte.

| | Assist | Klar NLU |
|---|---|---|
| 9.922 Sätze, DE/EN-Suiten | **31,3 %** | **fail = 0** auf Klar-Gates (als 100 % der Oracle-Fälle veröffentlicht) |
| Hausbefehle ohne OOD-Ablehnung | **24,5 %** | 100 % |
| Lehrbuch-Lichtphrasen (`full_home` quick) | **~94 %** | 100 % |
| Multi-Intent, Timer, Klärung, Follow-up | **0 %** | 100 % |

**Klar trifft auf diesen Testsätzen etwa 3,2× so oft wie Assist.** Bei echten Hausbefehlen (ohne geschenkte OOD-Treffer, weil nichts matched) **4,1×**. Bei Sätzen, die Assist-Templates ohnehin vorsehen, ist der Abstand klein (etwa 1,06×).

Klar-Zahlen: `cargo nextest run --locked` auf `voice_suite` und `full_home` de/en, `--run-ignored all`, Default-Nextest-Profil (alle Kerne, kein Thread-Deckel). Assist: HassIL 3.11.0 und `home-assistant-intents` 2026.7.30, Slot-Listen `name` / `area` / `floor` aus jeder `home_config.yaml` (wie der Default-Agent in HA Core). Die Zahlen unten sind diese Messung auf DE/EN-Oracles — kein Anspruch, dass jede kompilierte Locale bei fail = 0 liegt.

## Aktuelle Zahlen: das CI-Artefakt

Die Tabellen auf dieser Seite sind die Runde vom August 2026: HassIL allein, 3.11.0 mit Intents 2026.7.30. Home Assistant hat dem Default-Agenten inzwischen einen Gazetteer-Fallback gegeben, `hassil` allein beschreibt ihn nicht mehr. Maßgeblich sind die Zahlen, die CI bei jedem Pull Request erzeugt, Job `benchmark` in `ci.yml`:

- `klar eval gate` bewertet das Held-out-Korpus (`tests/datasets/{family_home_en,familienhaus_de}/m7_heldout`, mindestens 500 In-Domain-Sätze je Sprache) und bricht bei den Gates unten ab.
- `scripts/bench_assist.py --suite heldout_en --suite heldout_de` lässt den Default-Agenten von Home Assistant auf denselben Sätzen laufen, **erst hassil, dann der Gazetteer-Matcher für Englisch**, wie Core. Beide Werte werden geschrieben: der ganze Agent und hassil allein.
- `scripts/benchmark_report.py` verbindet beide Läufe je Sprache zu `benchmark.json` und einer Tabelle in der Job-Zusammenfassung, mit Commit-SHA und Paketversionen. Läufe verschiedener Commits oder ohne volle SHA verweigert es. Das Artefakt heißt `benchmark-<sha>`.

Die Assist-Pakete sind in `scripts/requirements-assist-bench.txt` auf dieselben Versionen wie `tests/ha_real/requirements.txt` festgelegt; ein Test schlägt fehl, wenn die Dateien auseinanderlaufen.

Assist wird bei einem solchen Korpus doppelt gezählt: über alle Sätze, wo auch für Assist das Nicht-Erkennen eines Out-of-Domain-Satzes als richtig gilt, und nur über die In-Domain-Sätze. Zitiert wird der In-Domain-Wert. Den Gazetteer gibt es nur für Englisch (`gazetteer_languages` im Lauf), Deutsch bleibt also hassil allein, bis Core mehr ausliefert.

Klars Gates auf diesem Korpus (`src/eval/mod.rs`):

| Gate | Grenze |
|---|---|
| Held-out-Sätze / In-Domain-Sätze je Sprache | ≥ 500 / ≥ 500 |
| Out-of-Domain-Sätze ohne Reject (`reject_fnr`, Chat zählt als Fehler) | ≤ 1 % |
| Abgelehnte In-Domain-Sätze (`reject_fpr`) | ≤ 2 % |
| Out-of-Domain-Sätze, auf die gehandelt oder nachgefragt wird (`reject_unsafe`) | 0 |
| Tippfehler-Erholung (ein fehlender Buchstabe im Gerätenamen) | ≥ 70 % |

Eine Konfidenz-Zahl gibt es nicht mehr. Die `confidence` eines Parse ist ein Ranking-Wert hinter den Entscheidungsbändern, keine Wahrscheinlichkeit, und ein Reject trägt 0,0; als Wahrscheinlichkeit gewertet ergab sie ein ECE von 0,89, und sie ans Korpus anzupassen hätte das nur verdeckt. ECE und Brier sind deshalb aus der Scorecard entfernt.

## Suiten

| Suite | Sätze | Assist | Klar | Faktor |
|-------|------:|-------:|-----:|-------:|
| Wohnung DE (`wohnung_mittel`) | 406 | 37,2 % | 100 % | 2,7× |
| Wohnung EN (`wohnung_en`) | 129 | 5,4 % | 100 % | 18× |
| Familienhaus DE | 2.596 | 39,5 % | 100 % | 2,5× |
| Family home EN | 4.316 | 21,2 % | 100 % | 4,7× |
| Full-home DE quick | 63 | 93,7 % | 100 % | 1,07× |
| Full-home EN quick | 72 | 94,4 % | 100 % | 1,06× |
| Full-home DE full | 1.123 | 37,7 % | 100 % | 2,7× |
| Full-home EN full | 1.217 | 37,5 % | 100 % | 2,7× |

Wohnung EN ist ein Ausreißer nach unten: Areas heißen *Wohnzimmer* / *Küche*, die Sätze sind englisch (`turn on the living room lights`). Assist matched `{area}` nur als ganzen Listeneintrag; Alias `living` reicht nicht für `living room`. Klar setzt Aliase zusammen.

Die Familien-Suiten enthalten auch Held-out/OOD. Assist bekommt dort 100 % „Reject“, weil nichts matched — das hebt die Gesamtquote. Ohne diese 899 Sätze: Assist **24,5 %**.

Klar-Gates zählen gegen die Oracles; der Parser ist nur noch V2.

## Wo Assist bricht

| Kategorie | Assist | Klar |
|-----------|-------:|-----:|
| Musik | 85 % | 100 % |
| Listen | 41 % | 100 % |
| Lichter | 37 % | 100 % |
| Klima | 6 % | 100 % |
| Statusfragen | 3 % | 100 % |
| Timer | 0 % | 100 % |
| Mehrere Intents | 0 % | 100 % |
| Klärung | 0 % | 100 % |
| Follow-up (`mach es aus`) | 0 % | 100 % |

Von 6.815 Assist-Fehlern sind 5.840 **kein Template-Match**. Der Rest ist meist das falsche Ziel oder der falsche Intent (`Tür zu` als Cover statt Lock).

Beispiele:

- `Mach die Lichter in Kinderzimmer 3 an und Mach die Lichter am Eingang aus` — Assist: kein Match; Klar: zwei Intents.
- `Heizung Wohnzimmer auf 23 Grad` — Assist: Klima, oft falsches Ziel.
- `Wie ist der Status der Küche` — Assist: oft kein Match.

## Methode

1. Jede YAML-Suite unter `tests/datasets/` lädt dieselbe `home_config.yaml` wie Klar.
2. HassIL bekommt dieselben Namen, Aliase, Areas und Floors als Slot-Listen, plus Domain-Context — analog zu `default_agent.py` in Home Assistant.
3. `recognize_best(..., best_slot_name="name")` wie Core.
4. Der letzte Turn eines Dialogs wird gegen `conditions` oder `nlu_expect` geprüft (gleiche Semantik wie `tests/voice_suite_support`).
5. Klar läuft über nextest gegen dieselben Dateien.

**Nicht** `conversation.process` gegen eine Live-Instanz: der Agent würde Intents ausführen. HassIL lokal ist die Assist-NLU ohne Nebenwirkungen.

Assist ist zustandslos (kein Klar-Session-Follow-up). Das ist Absicht: so arbeitet der Default-Agent ohne LLM.

## Selbst nachfahren

Rust 1.100+, Python 3.12+, [cargo-nextest](https://nexte.st/). Kein Live-Home-Assistant nötig.

### Klar (Referenz)

```bash
cargo nextest run --test voice_suite --test full_home --no-capture --run-ignored all \
  -E 'binary(voice_suite) or test(full_home_quick_de) or test(full_home_quick_en) or test(full_home_full_de) or test(full_home_full_en)'
```

Die `full`-Tests sind `#[ignore]` und laufen nur mit `--run-ignored all`. CI führt de/en `full` im Job `dataset-suites` auf jedem Pull Request aus; bekannte Fehlschläge stehen als Obergrenze in `tests/fixtures/suite_bounds.yaml`. Nextest nutzt alle Kerne (`test-threads = num-cpus` in `.config/nextest.toml`). Nicht `--test-threads=1` setzen.

Ausgabezeilen wie `394 Sätze  394 ok  0 fehl  100.0%` sind die Klar-Quote.

### Assist (HassIL)

```bash
python3 -m venv .venv-assist
.venv-assist/bin/pip install 'hassil>=2' home-assistant-intents pyyaml
.venv-assist/bin/python scripts/bench_assist.py
```

JSON landet in `target/assist_bench.json`. Einzelne Suiten:

```bash
.venv-assist/bin/python scripts/bench_assist.py --suite wohnung_mittel --suite full_home_de_quick
.venv-assist/bin/python scripts/bench_assist.py --out /tmp/assist_bench.json
```

Die Assist-Quote ist `overall.accuracy` bzw. `suites.<name>.accuracy`. Vergleich: Klar-nextest 100 % Fail=0 auf den DE/EN-Gates gegen diese Assist-Zahl.

## Weitere Sprachen

Diese Runde ist DE/EN, weil das die handgeschriebenen Referenzpacks und die härtesten Gates sind. Dieselben Suiten existieren bereits für die kompilierten Locales (`tests/datasets/full_home/{code}/`, `tests/datasets/parity/`).

Geplant:

- `full_home` quick + full für weitere HassIL-Sprachen (fr, nl, es, it, …), sobald die Locale-Gates bei Klar `fail == 0` sind
- Parity-Wohnung gegen Assist-Templates derselben Sprache
- Kein stilles Mischen von Lexika; jede Locale nutzt denselben Weg und eine veröffentlichte Stufe, siehe [Sprachen](languages.md)

HassIL-Intents gibt es nicht für jedes Klar-Pack gleich tief. Ein späterer Lauf sagt dann pro Sprache, ob Assist-Templates überhaupt existieren — nicht nur, ob Klar den Satz kann.

## Siehe auch

- [Tests](testing.md) — Suiten, Oracles, nextest
- [Sprachen](languages.md) — Packs und Locales
- [Architektur](architecture.md) — warum Klar regelbasiert bleibt
- [Einstieg](getting-started.md) — Assist-Pipeline auf Klar stellen
