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

Local-first deterministic voice platform for Home Assistant — **67 compiled languages**, pure-Rust **NLU**, **Klar Voice** (Wyoming STT & TTS, speaker recognition, VoxLock isolation, built-in ONNX STT/TTS, 8 TTS engines & **~200–315 ms Turbo Preset**), **RBAC**, and **native Home Assistant MCP & AI Task** in one single binary.

On the measured DE/EN household suites Klar gates at **fail = 0** vs Assist **31.3%** ([benchmark](docs/en/benchmark-assist.md)). Parse stays deterministic and on-device; optional LLM, Wikipedia/Wikidata, and news are off by default. Klar executes house commands; an LLM only talks.

**Household path:** [Getting started](docs/en/getting-started.md) — install the pieces below → expose entities → Assist pipeline → five phrases → Mapping. If something misses: [troubleshooting](docs/en/troubleshooting.md).

**Breaking V2:** HTTP parse is only `POST /api/v2/parse` (`schema_version: "2.0"`). Upgrade the Rust engine and the Home Assistant integration together. `POST /api/parse` is gone. Existing `klar_nlu.json` overlays still load; `klar migrate import --from` dry-runs conflicts, orphans, and unsafe settings before a V2 save.

```text
“Licht im Wohnzimmer an”     →  HassTurnOn       area=wohnzimmer  domain=light
“Set the garage door to 40%” →  HassSetPosition  cover.garage_door
“Spiel Queen” / “Play Queen” →  Music Assistant  search-and-play
```

## What Klar does

### Deterministic NLU (67 Languages)
- Home commands: lights, climate, covers, locks, fans, media (including Music Assistant), timers, lists, scenes, floor & room status
- Multiple clauses (`living room and kitchen`, `turn the lights off and set heat to 21`)
- Clarification when a device is ambiguous, confirmation for risky actions (locks, garage doors, room-wide actions), and session follow-ups (`turn it off`)
- **11 personalities** (`default`, `jarvis`, `butler`, `locker`, `fuersorglich`, `party`, `sarkastisch`, `grantig`, `pirat`, `hippie`, `gollum`) plus **No-Code Reply Format Studio** and **Visual Signal-Rail Studio**
- Optional LLM fallback for chit-chat, opt-in Wikidata/Wikipedia grounding (`web_lookup`), opt-in news briefings (`news_briefing`), and optional LLM reply refine — device control always stays deterministic in Klar

### Klar Voice — Full Pure-Rust STT, Speaker Recognition & 8-Engine TTS
- **Wyoming STT (`10541`) & Wyoming TTS (`10542`)**: drop-in Assist satellite servers with HA 2025.8+ clause-streaming TTS (`synthesize-start` / `synthesize-chunk` / `synthesize-stop`)
- **Speaker Recognition & Isolation**: `Silero VAD v5`, `ReDimNet2` (`B3` accurate / `B1` light), `VoxLock v2` target-speaker isolation, stationary whine notch filter, pre-crop dilated-mask spectral denoise, automatic wakeword chime removal, 3-zone similarity threshold slider, and browser + universal satellite enrollment
- **Built-in Pure-Rust ONNX STT & Speculative Live Streaming**: 1-click downloadable `Whisper` (`Base`, `Small`, `Large v3 Turbo`), `NVIDIA Parakeet TDT 0.6B v3` (~42 ms CPU), `Cohere Transcribe 03-2026 Q4` (KV cache, ~161 ms CPU), plus **speculative live-streaming STT** (`audio.cpp` `cohere-transcribe-nano` at **~21–38 ms post-EOS**), Home Assistant STT entities (`ha_stt`), OpenAI HTTP, and upstream Wyoming
- **Automatic STT Trainer & 67-Language Boost**: learns ASR confusions from wrong cases & sessions, auto-repairs in `<0.2 ms` (Cologne phonetics, German far-field homophones & ITN), and feeds Tier-1 command boost
- **Unified Pure-Rust TTS (8 Engines / 44+ Voices + Voice Studio)**:
  - **Built-in Local ONNX (zero external server):** `Kokoro 82M ONNX` (German Martin & v1.0 INT8 54 voices) and `Piper VITS ONNX` (`de_DE-thorsten-high`, `en_US-lessac-medium`, ~104 ms CPU)
  - **Native Offline:** `SVOX PicoTTS` (`pico2wave`, 6 locales)
  - **Streaming HTTP/GPU:** `NeuTTS-Mini` (~20–55 ms TTFB + voice cloning), `MingTTS`, `QwenTTS / Qwen3-TTS` (9 CustomVoice speakers + prompt-based Voice Design + cloning), `Supertonic 3` (31 languages), `PocketTTS 100M` (streaming + cloning)
  - **TTS Voice Studio:** Standard voices, Saved voice library (`.json` export/import), Zero-Shot Voice Cloning (Mic / WAV / Klar recording), and Voice Design
  - **Zero-FFmpeg Native Home Assistant Streaming TTS (`tts.klar_nlu_klar_voice_tts`):** streams LLM deltas clause-by-clause through `POST /api/v2/voice/tts/stream` with `<0.05 ms` Rust resampling to exact satellite `16 kHz` WAV + pre-warmed `<1 ms` LRU reply cache
- **⚡ Turbo Preset & Auto-Benchmark (GPU · NPU · CPU · Hybrid):** 1-click `POST /api/v2/voice/presets/turbo` (`0.14s` Turbo EOS, speculative live STT, streaming TTS, warm cache) + truthful parallel-lane Gantt latency waterfall

### Household Profiles, RBAC & Home Assistant Platform Integration
- **My Profile (`Mein Profil`)**: per-person Klar color, non-blocking satellite LED blink effects on recognition, personal Klar personality, personal extra prompt, preferred TTS voice, and personal HA calendar/todo/playlist links
- **RBAC Access & Roles Studio**: Roles, People, Groups (also usable as satellite access policies), 3-state Allow/Confirm/Deny matrix, spatial scopes, schedules, and Live Permission Simulator
- **Native Home Assistant Entities**: Conversation Agent (`conversation.klar_nlu`), Streaming TTS (`tts.klar_nlu_klar_voice_tts`), AI Task (`ai_task.klar_nlu_ki_aufgabe` incl. `EVALUATE`), Native HA MCP Server (`/api/mcp/klar_nlu`), and the **67-language Operator Console** with **Lotse** AI setup assistant

## Home Assistant

Klar is two pieces. They do different jobs. Installing both does **not** make parsing more accurate.

| Piece | Role | Install it if… |
|-------|------|----------------|
| **Integration** | Conversation agent, native streaming TTS, AI Task & MCP server for Home Assistant | You want Assist to use Klar (always) |
| **App (add-on)** | Runs the Klar Rust engine (NLU + Klar Voice) in its own container and serves the Operator UI | You are on Home Assistant OS and want that UI |
| **Bundled engine** | Same integration downloads the GitHub Release and starts the engine inside Core | You have no App (Container / Core, or HAOS without the App) |

Pick **one** engine host. Do not run the App and the bundled engine together.

- **Home Assistant OS:** install **both** — the integration for Assist, the App for the engine and Operator UI. Sidebar **Klar** is the App; Lovelace **Klar** is only the last Assist turn.
- **No Supervisor:** the integration only, and keep **Start the bundled engine (no App)** at setup.
- **App without the integration:** the Operator UI can open, but Assist will not use Klar.

[![Open your Home Assistant instance and open a repository inside the Home Assistant Community Store.](https://my.home-assistant.io/badges/hacs_repository.svg)](https://my.home-assistant.io/redirect/hacs_repository/?owner=FABBricate-IT-Solutions&repository=klar-ha-nlu&category=integration)

1. Click the badge, or Settings → Marketplace → Add from link → `https://github.com/FABBricate-IT-Solutions/klar-ha-nlu` as **Integration**. A custom repository needs a GitHub connection. Before 2026.11 the same URL is HACS → Integrations → ⋮ → Custom repositories. An existing HACS install moves over on the first start of 2026.11.
2. Download **Klar** and restart Home Assistant
3. On Home Assistant OS, also add the [App repository](https://my.home-assistant.io/redirect/supervisor_add_addon_repository/?repository_url=https%3A%2F%2Fgithub.com%2FFABBricate-IT-Solutions%2Fklar-ha-nlu), install **Klar**, and start it
4. [![Open your Home Assistant instance and start setting up a new integration.](https://my.home-assistant.io/badges/config_flow_start.svg)](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu) — with the App running pick **Use the Klar App or Docker**; without it pick **Start the bundled engine (no App)**
5. Expose the devices you want to talk to (Settings → Voice assistants → Expose)
6. Assist pipeline:
   - **Conversation engine:** `Klar` (`conversation.klar_nlu`)
   - **Speech-to-text (optional):** `klar-voice` (`stt.klar_voice` via Wyoming port `10541`) or any STT engine
   - **Text-to-speech (optional):** `Klar Voice TTS` (`tts.klar_nlu_klar_voice_tts`) or Wyoming TTS (`10542`)
7. Personality, LLM, Klar Voice, RBAC, and refine live in the Klar Operator UI — not in the Home Assistant options form

Step-by-step with example phrases: [docs/en/getting-started.md](docs/en/getting-started.md). Details: [docs/en/home-assistant.md](docs/en/home-assistant.md).

Release candidates: Configure → **Release channel** → Staging. That points at `http://klar-nlu-staging:10520` or the latest GitHub prerelease. Stable goes back to `http://klar-nlu:10520`. See [releases](docs/en/releases.md).

### Docker

Pin the image tag to the engine CalVer (same as `Cargo.toml` / the GitHub Release). Current tree: **2027.1.1**. Mount a writable `/data` so calibration, voiceprints, ONNX models, and settings survive restarts.

```bash
docker run --rm --network host \
  -v /path/to/homeassistant/config:/config:ro \
  -v /path/to/klar-data:/data \
  ghcr.io/fabbricate-it-solutions/klar-nlu:2027.1.1
```

Integration URL: `http://127.0.0.1:10520`. Images also exist per arch (`klar-nlu-amd64`, `klar-nlu-aarch64`). RC images: tag `staging`.

Manual install: copy `custom_components/klar_nlu` to `config/custom_components/klar_nlu`, then restart.

Details: [docs/en/home-assistant.md](docs/en/home-assistant.md)

## Documentation

| Topic | English | Deutsch |
|-------|---------|---------|
| Getting started | [docs/en/getting-started.md](docs/en/getting-started.md) | [docs/getting-started.md](docs/getting-started.md) |
| Troubleshooting and privacy | [docs/en/troubleshooting.md](docs/en/troubleshooting.md) | [docs/troubleshooting.md](docs/troubleshooting.md) |
| Home Assistant | [docs/en/home-assistant.md](docs/en/home-assistant.md) | [docs/home-assistant.md](docs/home-assistant.md) |
| HTTP and Wyoming API | [docs/en/api.md](docs/en/api.md) | [docs/api.md](docs/api.md) |
| Languages | [docs/en/languages.md](docs/en/languages.md) | [docs/languages.md](docs/languages.md) |
| Architecture | [docs/en/architecture.md](docs/en/architecture.md) | [docs/architecture.md](docs/architecture.md) |
| Tests | [docs/en/testing.md](docs/en/testing.md) | [docs/testing.md](docs/testing.md) |
| Releases | [docs/en/releases.md](docs/en/releases.md) | [docs/releases.md](docs/releases.md) |
| Acknowledgments | [ACKNOWLEDGMENTS.md](ACKNOWLEDGMENTS.md) | [ACKNOWLEDGMENTS.md](ACKNOWLEDGMENTS.md) |
| Contributing | [CONTRIBUTING.md](CONTRIBUTING.md) | |

## How it is organized

The Rust engine is split into clear layers:

- `src/types/` defines intents, `ParseOutcome`, settings, and the home graph.
- `src/nlu/` ranks candidates and applies confidence, OOD, confirm, RBAC, and multi-intent policy.
- `src/parse/` tokenizes, detects actions, resolves targets, and fills slots.
- `src/home/` loads Home Assistant registries, overlays, expose data, roles, and the built-in sample home.
- `src/voice/` runs Klar Voice: Silero VAD, ReDimNet2 speaker match, VoxLock isolation, DSP denoise/whine notch, built-in ONNX STT (Whisper/Parakeet/Cohere), speculative live STT, 8-engine Rust TTS (Kokoro/Piper/PicoTTS/NeuTTS/Ming/Qwen/Supertonic/Pocket), auto-benchmark, Turbo preset, STT trainer, and Wyoming STT/TTS servers.
- `src/rbac/` owns multi-role household access control, groups, schedules, and permission simulation.
- `src/lookup/` & `src/news/` provide opt-in Wikidata/Wikipedia grounding and RSS news briefings.
- `src/eval/` and `src/migrate.rs` own held-out scorecards and the one-shot V1 overlay import.
- `src/io/` owns HTTP, Wyoming, shared runtime state, token handling, Lotse trainer, and reloads.

## Quick start (from source)

Rust 1.100+, then:

```bash
cargo run --release -- \
  --config-dir /path/to/ha-config \
  --data-dir /path/to/klar-data \
  --http 0.0.0.0:10520 \
  --wyoming 0.0.0.0:10500 \
  --wyoming-stt 0.0.0.0:10541 \
  --wyoming-tts 0.0.0.0:10542
```

Without an HA config Klar uses a built-in sample home.

| Port  | Service                                          |
|-------|--------------------------------------------------|
| 10520 | Web UI (67 locales) and HTTP API (`/api/v2/...`) |
| 10500 | Wyoming Intent                                   |
| 10541 | Wyoming STT (Klar Voice)                         |
| 10542 | Wyoming TTS (Klar Voice Streaming TTS)           |

UI: <http://127.0.0.1:10520> — React operator console (Home, Voice & My Profile, Conversations, Rules, House / Mapping, Settings).

Useful checks while developing:

```bash
cargo fmt --check
cargo check
cargo nextest run
cargo run --quiet -- lang validate packs
cargo run --quiet -- eval bench --repeat 8
cargo build --release
```

Do not run `scripts/lang_packs/generate.py` in pre-commit. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Releases

Changelogs come from [git-cliff](https://git-cliff.org/) and [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:`, …). See [CHANGELOG.md](CHANGELOG.md).

Every merge to `main` bumps the [Home Assistant CalVer](https://developers.home-assistant.io/docs/versioning/) (`YYYY.M.PATCH`), writes the changelog, and tags. The Build workflow then attaches linux-x86_64 and linux-aarch64 tarballs and GHCR images to the GitHub Release. **Actions → Release → Run workflow** remains for a manual override.

Dependabot opens weekly PRs for crates and Actions; `cargo-audit` and `cargo-deny` run on every change.

## Tests

```bash
cargo nextest run
```

The enforced voice-suite gates are documented in [docs/en/testing.md](docs/en/testing.md). DE/EN oracle suites aim for fail = 0; generated comparison locales use the ceilings in `tests/fixtures/suite_bounds.yaml`.

## Acknowledgments

This project was vibe coded and stands on the shoulders of extraordinary open-source work:

- **[Sophia NLU](https://nlu.to/ha/)** by Aquila Labs — if you want an English-first Home Assistant NLU built with dedicated English craft, check out Sophia NLU. Klar’s English `family_home` voice tests come from their public MIT [HA voice test suite](https://git.cicero.sh/aquila/ha-voice-test-suite/) ([`tests/datasets/NOTICE`](tests/datasets/NOTICE)).
- **Home Assistant, Open Home Foundation, Rhasspy (Wyoming & Piper), and Music Assistant** — the open smart-home and voice standards Klar integrates with natively.
- **Voice & Speech AI Models:** [Silero VAD v5](https://github.com/snakers4/silero-vad), [ID R&D ReDimNet2](https://github.com/IDRnD/ReDimNet), [VoxLock v2](https://huggingface.co/arbazsiddiqui/voxlock), OpenAI/ONNX Community Whisper, [NVIDIA Parakeet TDT](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3), [Cohere Transcribe](https://huggingface.co/CohereLabs/cohere-transcribe-03-2026), [Kokoro-82M ONNX](https://github.com/thewh1teagle/kokoro-onnx) & [German Martin](https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin), [Piper Voices](https://huggingface.co/rhasspy/piper-voices) (Thorsten Müller & Lessac), eSpeak NG, SVOX PicoTTS, NeuTTS-Mini, MingTTS, [Qwen3-TTS](https://github.com/QwenLM/Qwen3-TTS), Supertonic 3, and PocketTTS.
- **Runtime & Tooling:** Microsoft ONNX Runtime & [`ort`](https://github.com/pykeio/ort), the Rust ecosystem, Wikimedia (Wikidata & Wikipedia), React/Vite/Tailwind/Base UI/shadcn/ui, and [Spook](https://spook.boo/).

Full upstream table and licenses: **[ACKNOWLEDGMENTS.md](ACKNOWLEDGMENTS.md)**.

## License

[MIT](LICENSE) — Copyright 2026–2027 FABBricate IT Solutions
