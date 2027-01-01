# Klar

<div align="center">

<img src="docs/social-preview.png" alt="Klar" width="640">

</div>

[English](README.md) · [Deutsch](README.de.md) · [Acknowledgments](ACKNOWLEDGMENTS.md)

[![CI](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/ci.yml/badge.svg)](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/ci.yml)
[![Security](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/security.yml/badge.svg)](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/security.yml)
[![Build](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/build.yml/badge.svg)](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/build.yml)
[![Validate](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/validate.yml/badge.svg)](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/actions/workflows/validate.yml)
[![HACS Custom](https://img.shields.io/badge/HACS-Custom-orange.svg)](https://github.com/hacs/integration)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Lokale, deterministische Sprachplattform für Home Assistant — **67 kompilierte Sprachen**, Pure-Rust **NLU**, **Klar Voice** (Wyoming STT & TTS, Sprechererkennung, VoxLock-Isolation, eingebaute ONNX-STT/TTS-Modelle, 8 TTS-Engines & **~200–315 ms Turbo-Preset**), **RBAC** sowie **nativer Home-Assistant-MCP-Server & AI Task** in einer einzigen Binary.

Auf den gemessenen DE/EN-Haushalten gated Klar mit **fail = 0** gegen Assist **31,3 %** ([Benchmark](docs/benchmark-assist.md)). Parse bleibt deterministisch und lokal; optionales LLM, Wikipedia/Wikidata und News sind standardmäßig aus. Klar steuert das Haus; ein LLM redet nur.

**Haushaltsweg:** [Einstieg](docs/getting-started.md) — Teile unten installieren → Entitäten freigeben → Assist-Pipeline → fünf Sätze → Zuordnung. Wenn etwas fehlt: [Fehlerbehebung](docs/troubleshooting.md).

**Breaking V2:** HTTP-Parse läuft nur noch über `POST /api/v2/parse` (`schema_version: "2.0"`). Rust-Engine und Home-Assistant-Integration zusammen aktualisieren. `POST /api/parse` entfällt. Vorhandene `klar_nlu.json`-Overlays laden weiter; `klar migrate import --from` prüft Konflikte, Waisen und unsichere Settings, bevor V2 geschrieben wird.

```text
„Licht im Wohnzimmer an“     →  HassTurnOn       area=wohnzimmer  domain=light
„Set the garage door to 40%“ →  HassSetPosition  cover.garage_door
„Spiel Queen“ / „Play Queen“ →  Music Assistant  Suche & Wiedergabe
```

## Was Klar macht

### Deterministische NLU (67 Sprachen)
- Hausbefehle: Licht, Klima, Cover, Schloss, Lüfter, Medien (inkl. Music Assistant), Timer, Listen, Szenen, Etagen- & Raumstatus
- Mehrere Klauseln (`Wohnzimmer und Küche`, `mach das Licht aus und die Heizung auf 21`)
- Rückfragen bei Mehrdeutigkeit, Bestätigung für riskante Aktionen (Schlösser, Garagentore, Raum-Befehle) und Sitzungs-Follow-ups (`mach sie aus`)
- **11 Persönlichkeiten** (`default`, `jarvis`, `butler`, `locker`, `fuersorglich`, `party`, `sarkastisch`, `grantig`, `pirat`, `hippie`, `gollum`) plus **No-Code-Antwortformat-Studio** und **visuelles Signal-Rail-Studio**
- Optionaler LLM-Fallback für Smalltalk, Opt-in-Faktenabfrage über Wikidata/Wikipedia (`web_lookup`), Opt-in-Nachrichtenbriefings (`news_briefing`) und optionale LLM-Verfeinerung — Gerätesteuerung bleibt immer deterministisch bei Klar

### Klar Voice — Komplette Pure-Rust-Sprachpipeline (STT, Sprechererkennung & 8 TTS-Engines)
- **Wyoming STT (`10541`) & Wyoming TTS (`10542`)**: Drop-in-Server für Assist-Satelliten inkl. HA-2025.8+-Clause-Streaming-TTS (`synthesize-start` / `synthesize-chunk` / `synthesize-stop`)
- **Sprechererkennung & Isolation**: `Silero VAD v5`, `ReDimNet2` (`B3` präzise / `B1` leicht), `VoxLock v2` Zielsprecher-Isolation, Netzbrumm-/Whine-Notch-Filter, Pre-Crop-Spektral-Denoise mit dilatiertem Sprach-Masking, automatische Wakeword-Chime-Erkennung, 3-Zonen-Schwellwert-Slider sowie Browser- und Satelliten-Training
- **Eingebautes Pure-Rust-ONNX-STT & spekulatives Live-Streaming**: 1-Klick-Download für `Whisper` (`Base`, `Small`, `Large v3 Turbo`), `NVIDIA Parakeet TDT 0.6B v3` (~42 ms CPU), `Cohere Transcribe 03-2026 Q4` (KV-Cache, ~161 ms CPU), plus **spekulatives Live-Streaming-STT** (`audio.cpp` `cohere-transcribe-nano` mit **~21–38 ms nach Satzende**), Home-Assistant-STT-Entitäten (`ha_stt`), OpenAI-HTTP und Upstream-Wyoming
- **Automatischer STT-Trainer & 67-Sprachen-Boost**: lernt Verhörer aus Wrong-Cases & Sessions, repariert in `<0,2 ms` (Kölner Phonetik, deutsche Far-Field-Homophone & ITN) und speist den Tier-1-Befehls-Boost
- **Vereinheitlichte Pure-Rust-TTS (8 Engines / 44+ Stimmen + Voice Studio)**:
  - **Eingebaut lokal via ONNX (ohne externen Server):** `Kokoro 82M ONNX` (German Martin & v1.0 INT8 54 Stimmen) und `Piper VITS ONNX` (`de_DE-thorsten-high`, `en_US-lessac-medium`, ~104 ms CPU)
  - **Nativ offline:** `SVOX PicoTTS` (`pico2wave`, 6 Sprachen)
  - **Streaming HTTP/GPU:** `NeuTTS-Mini` (~20–55 ms TTFB + Voice Cloning), `MingTTS`, `QwenTTS / Qwen3-TTS` (9 CustomVoice-Sprecher + Prompt-Voice-Design + Cloning), `Supertonic 3` (31 Sprachen), `PocketTTS 100M` (Streaming + Cloning)
  - **TTS Voice Studio:** Standard-Stimmen, gespeicherte Stimmen-Bibliothek (`.json` Export/Import), Zero-Shot Voice Cloning (Mikrofon / WAV / Klar-Aufnahme) und Voice Design
  - **Zero-FFmpeg-Streaming-TTS nativ in Home Assistant (`tts.klar_nlu_klar_voice_tts`):** streamt LLM-Tokens satzweise über `POST /api/v2/voice/tts/stream` mit `<0,05 ms` Rust-Resampling auf exakt `16 kHz` WAV + vorgewärmtem `<1 ms` LRU-Antwortcache
- **⚡ Turbo-Preset & Auto-Benchmark (GPU · NPU · CPU · Hybrid):** 1-Klick `POST /api/v2/voice/presets/turbo` (`0,14 s` Turbo-EOS, Live-Streaming-STT, Streaming-TTS, Warm-Cache) + wahrheitsgetreuer paralleler Gantt-Latenz-Waterfall

### Haushalts-Profile, RBAC & Home-Assistant-Integration
- **Mein Profil**: persönliche Klar-Farbe, non-blocking Satelliten-LED-Blink-Effekte bei Stimmerkennung, persönliche Klar-Persönlichkeit, persönlicher Extra-Prompt, bevorzugte TTS-Stimme und persönliche HA-Verknüpfungen (Kalender, Aufgabenliste, Mediaplayer)
- **RBAC Zugriff & Rollen**: Rollen, Personen, Gruppen (auch als Satelliten-Zugriffsregel), 3-Zustands-Matrix (Erlauben / Bestätigen / Verbieten), Raum-/Etagen-Scopes, Zeitpläne und Live-Rechtesimulator
- **Native Home-Assistant-Entitäten**: Conversation-Agent (`conversation.klar_nlu`), Streaming-TTS (`tts.klar_nlu_klar_voice_tts`), AI Task (`ai_task.klar_nlu_ki_aufgabe` inkl. `EVALUATE`), nativer HA-MCP-Server (`/api/mcp/klar_nlu`) und die **67-Sprachen-Operator-Konsole** mit **Lotse**-Einrichtungsassistent

## Home Assistant

Klar besteht aus zwei Teilen. Sie machen unterschiedliche Jobs. Beides zu installieren macht das Parsen **nicht** genauer.

| Teil | Rolle | Installieren, wenn… |
|------|-------|---------------------|
| **Integration** | Conversation-Agent, natives Streaming-TTS, AI Task & MCP-Server für Home Assistant | Assist Klar nutzen soll (immer) |
| **App (Add-on)** | Klar-Rust-Engine (NLU + Klar Voice) im eigenen Container + Operator-UI in der Seitenleiste | Home Assistant OS und diese UI gewünscht |
| **Mitgelieferte Engine** | Dieselbe Integration lädt das GitHub-Release und startet die Engine in Core | Keine App (Container / Core, oder HAOS ohne App) |

Nur **einen** Engine-Host. App und mitgelieferte Engine nicht gleichzeitig.

- **Home Assistant OS:** **beide** — die Integration für Assist, die App für Engine und Operator-UI. Seitenleiste **Klar** ist die App; Lovelace **Klar** ist nur der letzte Assist-Zug.
- **Ohne Supervisor:** nur die Integration, beim Setup **Mitgelieferte Engine starten (ohne App)** behalten.
- **App ohne Integration:** die Operator-UI kann öffnen, Assist nutzt Klar aber nicht.

[![Open your Home Assistant instance and open a repository inside the Home Assistant Community Store.](https://my.home-assistant.io/badges/hacs_repository.svg)](https://my.home-assistant.io/redirect/hacs_repository/?owner=FABBricate-IT-Solutions&repository=klar-ha-nlu&category=integration)

1. Badge klicken, oder Einstellungen → Marketplace → Über Link hinzufügen → `https://github.com/FABBricate-IT-Solutions/klar-ha-nlu` als **Integration**. Ein eigenes Repository braucht eine GitHub-Verbindung. Vor 2026.11 liegt dieselbe URL unter HACS → Integrationen → ⋮ → Benutzerdefinierte Repositories. Eine bestehende HACS-Installation zieht beim ersten Start von 2026.11 mit.
2. **Klar** herunterladen und Home Assistant neu starten
3. Unter Home Assistant OS zusätzlich das [App-Repository](https://my.home-assistant.io/redirect/supervisor_add_addon_repository/?repository_url=https%3A%2F%2Fgithub.com%2FFABBricate-IT-Solutions%2Fklar-ha-nlu) hinzufügen, **Klar** installieren und starten
4. [![Open your Home Assistant instance and start setting up a new integration.](https://my.home-assistant.io/badges/config_flow_start.svg)](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu) — mit laufender App **Klar-App oder Docker verwenden**; ohne App **Mitgelieferte Engine starten (ohne App)**
5. Geräte freigeben, mit denen ihr sprechen wollt (Einstellungen → Sprachassistenten → Freigeben)
6. Assist-Pipeline:
   - **Conversation-Engine:** `Klar` (`conversation.klar_nlu`)
   - **Sprache-zu-Text (optional):** `klar-voice` (`stt.klar_voice` über Wyoming-Port `10541`) oder beliebiges STT
   - **Text-zu-Sprache (optional):** `Klar Voice TTS` (`tts.klar_nlu_klar_voice_tts`) oder Wyoming-TTS (`10542`)
7. Persönlichkeit, LLM, Klar Voice, RBAC und Verfeinerung liegen in der Klar-Operator-UI — nicht im Home-Assistant-Optionsformular

Schritt für Schritt mit Beispielsätzen: [docs/getting-started.md](docs/getting-started.md). Ausführlich: [docs/home-assistant.md](docs/home-assistant.md).

Release Candidates: Konfigurieren → **Release-Kanal** → Staging. Das zeigt auf `http://klar-nlu-staging:10520` oder das neueste GitHub-Prerelease. Stable geht zurück auf `http://klar-nlu:10520`. Siehe [Releases](docs/releases.md).

### Docker

Image-Tag auf die Engine-CalVer pinnen (wie `Cargo.toml` / das GitHub-Release). Aktueller Stand: **2027.1.1**. Ein schreibbares `/data` mounten, damit Kalibrierung, Stimmprofile, ONNX-Modelle und Settings Neustarts überleben.

```bash
docker run --rm --network host \
  -v /pfad/zur/homeassistant/config:/config:ro \
  -v /pfad/zu/klar-data:/data \
  ghcr.io/fabbricate-it-solutions/klar-nlu:2027.1.1
```

Integrations-URL: `http://127.0.0.1:10520`. Es gibt auch Images pro Arch (`klar-nlu-amd64`, `klar-nlu-aarch64`). RC-Images: Tag `staging`.

Manuell: `custom_components/klar_nlu` nach `config/custom_components/klar_nlu` kopieren, dann neu starten.

Ausführlich: [docs/home-assistant.md](docs/home-assistant.md) · [English](docs/en/home-assistant.md)

## Dokumentation

| Thema | English | Deutsch |
|-------|---------|---------|
| Einstieg | [docs/en/getting-started.md](docs/en/getting-started.md) | [docs/getting-started.md](docs/getting-started.md) |
| Fehlerbehebung und Datenschutz | [docs/en/troubleshooting.md](docs/en/troubleshooting.md) | [docs/troubleshooting.md](docs/troubleshooting.md) |
| Home Assistant | [docs/en/home-assistant.md](docs/en/home-assistant.md) | [docs/home-assistant.md](docs/home-assistant.md) |
| HTTP- und Wyoming-API | [docs/en/api.md](docs/en/api.md) | [docs/api.md](docs/api.md) |
| Sprachen | [docs/en/languages.md](docs/en/languages.md) | [docs/languages.md](docs/languages.md) |
| Architektur | [docs/en/architecture.md](docs/en/architecture.md) | [docs/architecture.md](docs/architecture.md) |
| Tests | [docs/en/testing.md](docs/en/testing.md) | [docs/testing.md](docs/testing.md) |
| Releases | [docs/en/releases.md](docs/en/releases.md) | [docs/releases.md](docs/releases.md) |
| Acknowledgments / Danksagung | [ACKNOWLEDGMENTS.md](ACKNOWLEDGMENTS.md) | [ACKNOWLEDGMENTS.md](ACKNOWLEDGMENTS.md) |
| Mitwirken | [CONTRIBUTING.md](CONTRIBUTING.md) | |

## Aufbau

Die Rust-Engine ist in klare Schichten geteilt:

- `src/types/` definiert Intents, `ParseOutcome`, Settings und den Home-Graph.
- `src/nlu/` rankt Kandidaten und wendet Confidence-, OOD-, Confirm-, RBAC- und Multi-Intent-Policy an.
- `src/parse/` tokenisiert, erkennt Aktionen, löst Ziele auf und füllt Slots.
- `src/home/` lädt Home-Assistant-Registries, Overlays, Expose-Daten, Rollen und die eingebaute Musterwohnung.
- `src/voice/` betreibt Klar Voice: Silero VAD, ReDimNet2-Sprechererkennung, VoxLock-Isolation, DSP-Denoise/Whine-Notch, eingebautes ONNX-STT (Whisper/Parakeet/Cohere), spekulatives Live-STT, 8-Engine-Rust-TTS (Kokoro/Piper/PicoTTS/NeuTTS/Ming/Qwen/Supertonic/Pocket), Auto-Benchmark, Turbo-Preset, STT-Trainer sowie Wyoming-STT/TTS-Server.
- `src/rbac/` enthält Multi-Rollen-Zugriffssteuerung, Gruppen, Zeitpläne und Rechtesimulator.
- `src/lookup/` & `src/news/` liefern Opt-in-Wikidata/Wikipedia-Fakten und RSS-Nachrichtenbriefings.
- `src/eval/` und `src/migrate.rs` liefern Held-out-Scorecards und den einmaligen V1-Overlay-Import.
- `src/io/` enthält HTTP, Wyoming, gemeinsamen Runtime-State, Token-Handling, Lotse-Trainer und Reloads.

## Schnellstart (aus dem Quellcode)

Rust 1.100+, dann:

```bash
cargo run --release -- \
  --config-dir /pfad/zur/ha-config \
  --data-dir /pfad/zu/klar-data \
  --http 0.0.0.0:10520 \
  --wyoming 0.0.0.0:10500 \
  --wyoming-stt 0.0.0.0:10541 \
  --wyoming-tts 0.0.0.0:10542
```

Ohne HA-Config nutzt Klar eine eingebaute Musterwohnung.

| Port  | Dienst                                        |
|-------|-----------------------------------------------|
| 10520 | Web-UI (67 Sprachen) und HTTP-API (`/api/v2`) |
| 10500 | Wyoming Intent                                |
| 10541 | Wyoming STT (Klar Voice)                      |
| 10542 | Wyoming TTS (Klar Voice Streaming TTS)        |

UI: <http://127.0.0.1:10520> — React-Operator-Konsole (Home, Stimme & Mein Profil, Gespräche, Regeln, Haus / Zuordnung, Einstellungen).

Nützliche Checks bei der Entwicklung:

```bash
cargo fmt --check
cargo check
cargo nextest run
cargo run --quiet -- lang validate packs
cargo run --quiet -- eval bench --repeat 8
cargo build --release
```

`scripts/lang_packs/generate.py` nicht im Pre-Commit ausführen. Siehe [CONTRIBUTING.md](CONTRIBUTING.md).

## Releases

Changelogs kommen von [git-cliff](https://git-cliff.org/) und [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, …). Siehe [CHANGELOG.md](CHANGELOG.md).

Jeder Merge auf `main` erhöht die [Home-Assistant-CalVer](https://developers.home-assistant.io/docs/versioning/) (`YYYY.M.PATCH`), schreibt das Changelog und taggt. Der Build-Workflow hängt danach linux-x86_64- und linux-aarch64-Tarballs sowie GHCR-Images an das GitHub Release. **Actions → Release → Run workflow** bleibt für einen manuellen Override.

Dependabot öffnet wöchentlich PRs für Crates und Actions; `cargo-audit` und `cargo-deny` laufen bei jeder Änderung.

## Tests

```bash
cargo nextest run
```

Die verbindlichen Voice-Suite-Schwellen stehen in [docs/testing.md](docs/testing.md). DE/EN-Oracle-Suiten zielen auf fail = 0; generierte Vergleichs-Locales nutzen die Decken in `tests/fixtures/suite_bounds.yaml`.

## Acknowledgments / Danksagung

Dieses Projekt ist vibe-coded und baut auf herausragender Open-Source-Arbeit auf:

- **[Sophia NLU](https://nlu.to/ha/)** von Aquila Labs — wer ein englischsprachiges Home-Assistant-NLU von jemandem sucht, der viel Sorgfalt in diese Sprache steckt, sollte Sophia NLU anschauen. Klars englische `family_home`-Voice-Tests stammen aus ihrer öffentlichen MIT-[HA-Voice-Testsuite](https://git.cicero.sh/aquila/ha-voice-test-suite/) ([`tests/datasets/NOTICE`](tests/datasets/NOTICE)).
- **Home Assistant, Open Home Foundation, Rhasspy (Wyoming & Piper) und Music Assistant** — die offenen Smart-Home- und Sprachstandards, mit denen Klar nativ zusammenspielt.
- **Voice- & Speech-AI-Modelle:** [Silero VAD v5](https://github.com/snakers4/silero-vad), [ID R&D ReDimNet2](https://github.com/IDRnD/ReDimNet), [VoxLock v2](https://huggingface.co/arbazsiddiqui/voxlock), OpenAI/ONNX Community Whisper, [NVIDIA Parakeet TDT](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3), [Cohere Transcribe](https://huggingface.co/CohereLabs/cohere-transcribe-03-2026), [Kokoro-82M ONNX](https://github.com/thewh1teagle/kokoro-onnx) & [German Martin](https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin), [Piper Voices](https://huggingface.co/rhasspy/piper-voices) (Thorsten Müller & Lessac), eSpeak NG, SVOX PicoTTS, NeuTTS-Mini, MingTTS, [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS), Supertonic 3 und PocketTTS.
- **Runtime & Tooling:** Microsoft ONNX Runtime & [`ort`](https://github.com/pykeio/ort), das Rust-Ökosystem, Wikimedia (Wikidata & Wikipedia), React/Vite/Tailwind/Base UI/shadcn/ui und [Spook](https://spook.boo/).

Vollständige Übersicht mit Links und Lizenzen: **[ACKNOWLEDGMENTS.md](ACKNOWLEDGMENTS.md)**.

## Lizenz

[MIT](LICENSE) — Copyright 2026–2027 FABBricate IT Solutions
