# Architecture

[Deutsch](../architecture.md) · [English](architecture.md)

Klar combines a deterministic, rule-based **67-language NLU** (`src/nlu/`, `src/parse/`) with **Klar Voice** (`src/voice/` — pure-Rust Wyoming STT & TTS, speaker recognition, VoxLock isolation, built-in ONNX STT/TTS & 8-engine streaming TTS) and **RBAC** (`src/rbac/`) in a single binary. `nlu::parse` itself uses no model and no network; speech inference, optional LLM, and factual lookup live in strictly isolated layers.

Optionally the engine speaks an **OpenAI-compatible** chat API (`src/llm/`, SSE streaming) for the trainer and speech fallback. Python in the integration is glue: copy the HA agent's endpoint, stream tokens into the Assist chat log. See [adr-0002-openai-llm-client.md](../architecture/adr-0002-openai-llm-client.md).

Proposal to control Match / language seed / house in the operator UI and draw the parse path: [ADR 0001](../architecture/adr-0001-rules-and-trainer.en.md) · [plan](../architecture/adr-0001-plan.en.md) (ships on `staging`, not a main release).

Assist product logic (refine rules, fallback prompts, speech after HA execute) belongs in the engine, not the integration: [ADR 0003](../architecture/adr-0003-python-rust-boundary.en.md) · [plan](../architecture/adr-0003-plan.en.md) (also `staging`).

## Runtime map

Interactive Assist → `POST /api/v2/parse` → `nlu::parse` → intent path, with Git-verified source ranges. Open [runtime.html](../architecture/runtime.html) locally; the typed source is [runtime.architecture.json](../architecture/runtime.architecture.json).

[![Klar NLU runtime](../architecture/runtime.png)](../architecture/runtime.html)

## Pipeline

```
Text
  → fold_latin / tokenize
  → strip fillers (bitte, please, the, …)
  → detect_actions / resolve / fill slots
  → rank complete IntentPlans
  → safety policy          execute / confirm / clarify / reject / chat
  → ParseOutcome           plan only on execute
```

In Home Assistant the spoken line can get a personality cue and, if enabled, an LLM rewrite. The rewrite runs through Klar (`POST /api/v2/llm/chat`); the integration only streams into Assist. Optional local semantic adapters may propose a typed plan after a ranking reject; they never execute devices.

`nlu::parse` in `src/nlu/` is the entry point and returns `ParseOutcome` (`schema_version: "2.0"`). Before parsing, Klar binds the packs listed in `Settings.languages` (`de`, `en`, …). Confirm, clarify, and reject never serialize `plan` or `candidates`.

## Layers

| Module | Role |
|--------|------|
| `src/types/` | Intent, `ParseOutcome`, settings, and home graph data types |
| `src/nlu/` | Candidate ranking, confidence/OOD/confirm policy, semantic adapters |
| `src/lang/` | Per-language word lists, external packs, user overlays |
| `src/home/` | Home graph loading, overlay, expose filtering, roles, and policy |
| `src/parse/` | Tokenize, actions, resolve, slots, spoken replies |
| `src/eval/` | Held-out metrics, Assist comparison, scorecard, benches |
| `src/migrate.rs` | One-shot V1 overlay dry-run / V2 save |
| `src/session.rs` | Last target, pending clarify/confirm |
| `src/llm/` | OpenAI-compatible chat client, SSE, trainer prompt & AI Task evaluate |
| `src/voice/` | Klar Voice: Silero VAD, ReDimNet2, VoxLock, ONNX STT, live-streaming STT, 8-engine TTS, Turbo Preset, STT Trainer, Wyoming STT/TTS |
| `src/rbac/` | Multi-role RBAC, groups, spatial scopes, schedules & permission simulator |
| `src/lookup/` | Opt-in Wikidata/Wikipedia factual grounding |
| `src/news/` | Opt-in RSS news briefings |
| `src/io/` | HTTP (`/api/v2/...`), Wyoming, privacy-safe bundles, bootstrap |

## Module Tree

```text
src/
  types/             intent, ParseOutcome, settings, HomeGraph
  nlu/               ranking, policy, semantic adapters
  home/              registry/YAML loading, overlay, policy, roles
  lang/              packs, catalog, user overlays
  parse/             tokenize, actions, resolve, slots, replies
  eval/              held-out scorecard and benches
  migrate.rs         V1 overlay import report
  session.rs         conversation memory
  llm/               OpenAI-compatible client, SSE
  io/                HTTP, Wyoming, runtime state, redacted bundles
  main.rs            CLI (lang / eval / migrate) then io::run
```

`lib.rs` exports these layers. Internal parse helpers stay under `src/parse/`; Home Assistant loading and overlay logic stay under `src/home/`.

## Home graph

On startup Klar reads `core.entity_registry`, `core.device_registry`, and `core.area_registry` from `--config-dir` (usually `/config`). Display names come from the device when the entity has no name of its own (`has_entity_name`). If the registry is missing, `default_home()` is used.

Devices are matched by name, aliases, tags, and area. Generic words (`Licht`, `light`) stay at area level when a room has several lights — then Klar asks.

`home::load_merged(config_dir, data_dir)` builds the effective graph:

1. Load the HA registry or sample home.
2. Apply the overlay from `config_dir`.
3. If `data_dir != config_dir`, apply the overlay from `data_dir` on top.
4. Take `Settings` and custom sentences from the last matching overlay.

`HomeStore` holds the current `Arc<HomeGraph>` and hands snapshots to HTTP and Wyoming. Reloads watch the HA registry files; when they change, Klar reloads the graph and swaps it atomically.

```mermaid
flowchart TB
  configDir["config_dir"]
  dataDir["data_dir"]
  loadMerged["home::load_merged"]
  homeStore["HomeStore"]
  http["HTTP API"]
  wyoming["Wyoming"]
  parse["nlu::parse"]
  sessions["Sessions"]

  configDir --> loadMerged
  dataDir --> loadMerged
  loadMerged --> homeStore
  homeStore --> http
  homeStore --> wyoming
  http --> parse
  wyoming --> parse
  http --> sessions
  wyoming --> sessions
```

## Session

The same `conversation_id` shares a `Session`:

- last device / last area / last domain
- open clarify list (`Do you mean the ceiling or the lamp?`)
- pending confirm for risky lock/cover actions (plan stays in session until `yes`)
- `ja` / `yes` revalidates the stored plan against the current graph

## Intents

Klar emits the usual Assist intents, including:

`HassTurnOn`, `HassTurnOff`, `HassToggle`, `HassLightSet`, `HassClimateSetTemperature`, `HassGetState`, `HassSetPosition`, `HassFanSetSpeed`, `HassStartTimer`, `HassIncreaseTimer`, `HassShoppingListAddItem`, `HassMediaPause`, `HassMediaNext`, `HassVacuumStart`

Slots: `entity_id`, `area`, `floor`, `domain`, plus `brightness`, `temperature`, `position`, `percentage`, `color`, `duration` depending on the action.

## Limits

- No general world knowledge. “Tell me a joke” stays empty — in HA the fallback agent takes over.
- Parse/execute stays deterministic. After a chat/reject fallback, optional `allow_llm_tools` may advertise Home Assistant Assist tools (2026.9 prefixed names) on Klar’s conversation entity. Refine never gets those tools.
- One module, one job: above 500 lines a module carries an owner and its job in `scripts/guardrails.toml` (`python3 scripts/check_guardrails.py`); there is no hard line limit below that. A new language is a new pack, not a longer `match` list.
