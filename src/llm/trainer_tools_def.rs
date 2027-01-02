//! OpenAI function schemas for Lotse tools.

use serde_json::{json, Value};

pub fn openai_tools() -> Vec<Value> {
    vec![
        tool("list_languages", "Assist languages from settings.languages.", json!({"type": "object", "properties": {}})),
        tool(
            "search_house",
            "Search entities, areas, and floors on the live home graph by query `q` (also handles German compounds like 'wohnzimmerlicht' -> 'Wohnzimmer Licht'), room `area`, `domain` (light, climate, cover, media_player, switch, sensor, lock, fan), and/or `assist_only: true` (to list Assist-exposed devices). Exposed (Assist-visible) devices are returned first. Always call this fresh when asked which devices exist in a room or which devices are Assist-exposed.",
            object(
                &[
                    ("q", str_prop("Optional search text: entity_id, device name, compound name ('wohnzimmerlicht'), room name, alias, or domain word")),
                    ("area", str_prop("Optional area_id or room name filter, e.g. 'esszimmer' or 'Wohnzimmer'")),
                    ("domain", str_prop("Optional HA domain filter, e.g. light, climate, cover, media_player, switch")),
                    ("assist_only", json!({"type": "boolean", "description": "If true, return only Assist-exposed entities (up to 48)."})),
                ],
                &[],
            ),
        ),
        tool(
            "get_entity",
            "Inspect one graph entity by entity_id (e.g. climate.wohnzimmer_heizung_wohnzimmer): name, domain, area, aliases, tags, exposed, suggested_area, and live state + attributes (e.g. current_temperature, temperature, brightness) when synced by Home Assistant. Call immediately whenever the operator mentions an entity_id or asks for a device's current state/temperature.",
            object(&[("entity_id", str_prop("Exact entity_id, e.g. light.esszimmer"))], &["entity_id"]),
        ),
        tool("list_lexicon_paths", "Known lexicon set paths (SET_KEYS).", json!({"type": "object", "properties": {}})),
        tool(
            "get_lexicon",
            "Current lexicon overlay for a path. Slang only — not custom household sentences.",
            object(&[("language", str_prop("Assist pack")), ("path", str_prop("SET_KEYS path"))], &[]),
        ),
        tool("list_matchers", "Compiled matcher ids with overlay enable/precedence. Not govern seeds.", json!({"type": "object", "properties": {}})),
        tool("list_policies", "House policy rules on the overlay.", json!({"type": "object", "properties": {}})),
        tool(
            "list_seeds",
            "Govern safety seeds (lock/cover). House overlay may replace or set enabled:false. Not matchers — do not use apply_match.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "list_speech",
            "Speech-bank variants per house rule_id (language + personality + text).",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "list_gaps",
            "Entities that still need mapping. reason is missing_area or weak_name. Filter optionally by reason or domain. suggested_area is a hint. Paginated: offset + limit (default 40, max 80). Assign rooms with apply_area, not apply_aliases.",
            object(
                &[
                    ("offset", json!({"type": "integer", "description": "Skip this many gaps. Default 0."})),
                    ("limit", json!({"type": "integer", "description": "Page size. Default 40, max 80."})),
                    ("reason", str_prop("Optional filter: missing_area or weak_name")),
                    ("domain", str_prop("Optional HA domain filter, e.g. light, switch, climate, cover")),
                ],
                &[],
            ),
        ),
        tool(
            "get_health",
            "Live engine diagnostics: version, Home Assistant sync status/age, entity/area/floor/gap counts, overlay status, Wyoming listener, LLM status, and recent journal decision counts.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "inspect_voice_and_llm",
            "Inspect live host hardware (CPU/GPU/NPU/SIMD), active LLM, built-in Pure-Rust GGUF LLM models, Klar Voice STT/TTS settings, configurable TTS LRU cache metrics, and last benchmark latency. Call before recommending or running automatic configuration.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "explain_klar",
            "Klar architecture, setup path, trade-offs, or engine LLM. Returns a view the UI renders.",
            object(&[("topic", str_prop("architecture, setup, tradeoffs, or llm"))], &[]),
        ),
        tool(
            "try_sentence",
            "Parse one utterance on a throwaway Lab session. Does not touch live Assist sessions or open confirmations. preferred_area applies for this call only. nlu_rag overrides settings for this call only.",
            object(
                &[
                    ("text", str_prop("Utterance as spoken at home")),
                    ("language", str_prop("Assist pack")),
                    ("preferred_area", str_prop("area_id from list_areas; empty clears for this turn")),
                    ("conversation_id", str_prop("Informational Assist id for the card; not loaded")),
                    ("nlu_rag", json!({"type": "boolean", "description": "Override settings.nlu_rag for this parse only"})),
                ],
                &["text"],
            ),
        ),
        tool("list_areas", "Rooms on the home graph. Not floors — Wohnung is often a floor_id.", json!({"type": "object", "properties": {}})),
        tool("list_floors", "Floors on the home graph (floor_id, name, aliases).", json!({"type": "object", "properties": {}})),
        tool("count_house", "Entity, assist_exposed, area, floor, and leftover counts. Always distinguish total `entities` from `assist_exposed`.", json!({"type": "object", "properties": {}})),
        tool("list_engine", "Public engine and operator-chrome settings. No tokens or URLs.", json!({"type": "object", "properties": {}})),
        tool("list_phrases", "Custom sentence overlays (household phrases → intent). Not lexicon slang.", json!({"type": "object", "properties": {}})),
        tool(
            "list_turns",
            "Assist journal in the household's local time_zone. Last 24h / 200 turns. Returns `total_matched`, `intent_counts`, `time_zone`, and `turns` (with `when`, `text`, `speech`, `decision`, `names`, `entity_ids`). For counting intents ('how many get/set'), pass `all: true` and read `total_matched` / `intent_counts` — never mistake default `last=12` for a total count.",
            object(
                &[
                    ("last", json!({"type": "integer", "description": "Newest N turns. Default 12, max 80."})),
                    ("all", json!({"type": "boolean", "description": "Up to 80 newest matching turns (still reports exact total_matched and intent_counts)."})),
                    ("date", str_prop("YYYY-MM-DD in local time_zone")),
                    ("time", str_prop("HH:MM or HH:MM:SS in local time_zone (with date or today)")),
                    ("since", str_prop("YYYY-MM-DDTHH:MM[:SS] in local time_zone")),
                    ("until", str_prop("YYYY-MM-DDTHH:MM[:SS] in local time_zone")),
                    ("query", str_prop("Text, speech, intent name, entity_id, or evidence fragment")),
                    ("decision", str_prop("execute, reject, clarify, confirm, chat")),
                    ("conversation_id", str_prop("One Assist conversation")),
                ],
                &[],
            ),
        ),
        tool(
            "validate_proposal",
            "Dry-run a house/match/language proposal without writing. custom[] is household sentences (phrase + intent), not lexicon.",
            object(
                &[
                    ("layer", str_prop("match, language, house, or all")),
                    ("language", str_prop("Assist pack")),
                    ("policies", json!({"type": "array"})),
                    ("match_controls", json!({"type": "array"})),
                    ("language_overlay", json!({"type": "object"})),
                    ("custom", json!({"type": "array", "items": {"type": "object", "required": ["phrase", "intent"], "properties": {"phrase": {"type": "string"}, "intent": {"type": "string"}, "slots": {"type": "object"}}}})),
                    ("utterances", json!({"type": "array", "items": {"type": "string"}})),
                ],
                &[],
            ),
        ),
        tool(
            "apply_lexicon",
            "Add or remove slang/synonym words in a lexicon set path (e.g. nouns.media_nouns for TV/Glotze, nouns.light_nouns for light/Funzel, nouns.curtain_nouns for blinds, nouns.fan_nouns, nouns.door_nouns, cues.on_words, cues.off_words, cues.open_words, cues.close_words). Call immediately when asked to add slang. Not custom sentences — those are apply_phrases. Needs consent.",
            object(
                &[
                    ("language", str_prop("Assist pack from settings.languages, e.g. de or en (defaults to first configured pack)")),
                    ("path", str_prop("SET_KEYS path, e.g. nouns.media_nouns, nouns.light_nouns, nouns.curtain_nouns, cues.on_words")),
                    ("add", json!({"type": "array", "items": {"type": "string"}})),
                    ("remove", json!({"type": "array", "items": {"type": "string"}})),
                ],
                &["path"],
            ),
        ),
        tool(
            "apply_phrases",
            "Add or remove No-Code 67-language concept/slot patterns or literal household phrases mapped to a real HA intent (HassTurnOn, HassTurnOff, HassToggle, HassLightSet, HassGetState, HassClimateSetTemperature, HassSetPosition, HassMediaPause, HassSetVolume, HassTimerSet, …). Patterns support {verb:on|off|toggle|open|close|up|down|set|query}, {area}, {floor}, {entity}, {domain}, {number}, {number:brightness}, {number:temperature}, {color}, {any}, and synonym groups like kino|filmabend. Example: {\"add\":[{\"phrase\":\"kino|filmabend {area} {number:brightness}\",\"intent\":\"HassLightSet\"}]}. Call immediately when asked to create a No-Code rule. Needs consent.",
            object(
                &[
                    (
                        "add",
                        json!({"type": "array", "items": {"type": "object", "required": ["phrase", "intent"], "properties": {"phrase": {"type": "string", "description": "Literal phrase or 67-lang pattern using {verb:...}, {area}, {domain}, {number:brightness}, {color}, syn1|syn2"}, "intent": {"type": "string", "description": "Valid HA intent, e.g. HassLightSet, HassTurnOn, HassTurnOff, HassClimateSetTemperature"}, "slots": {"type": "object", "description": "Optional fixed slots like entity_id"}}}}),
                    ),
                    ("remove", json!({"type": "array", "items": {"type": "string"}, "description": "Exact phrases to drop"})),
                ],
                &[],
            ),
        ),
        tool(
            "apply_match",
            "Enable/disable or change precedence (lower number = earlier, e.g. P0 before P12) for compiled matcher ids (area_command, grounded_entities, media, timer, …). Call immediately when asked to change matcher priority or toggle a matcher. Not govern seeds — those use list_seeds / apply_house. Needs consent.",
            object(
                &[(
                    "match_controls",
                    json!({
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["id"],
                            "properties": {
                                "id": {"type": "string", "description": "Compiled matcher id, e.g. area_command, grounded_entities, media"},
                                "enabled": {"type": "boolean"},
                                "precedence": {"type": "integer", "minimum": 0, "description": "Lower runs earlier (P0 first)"}
                            }
                        }
                    }),
                )],
                &["match_controls"],
            ),
        ),
        apply_house_tool(),
        tool(
            "apply_aliases",
            "Merge spoken overlay aliases for a graph entity. Does not replace the list or assign rooms. Replace/remove aliases with apply_entity. Rooms: apply_area. Needs consent.",
            object(
                &[("entity_id", str_prop("entity_id")), ("aliases", json!({"type": "array", "items": {"type": "string"}}))],
                &["entity_id", "aliases"],
            ),
        ),
        tool(
            "apply_entity",
            "Set preferred / nlu_ignore, replace aliases, or remove aliases for one graph entity. Same overlay as Mapping. Rooms stay apply_area. Needs consent.",
            object(
                &[
                    ("entity_id", str_prop("entity_id")),
                    ("aliases", json!({"type": "array", "items": {"type": "string"}, "description": "Replace overlay alias list"})),
                    ("remove_aliases", json!({"type": "array", "items": {"type": "string"}})),
                    ("preferred", json!({"type": "boolean"})),
                    ("nlu_ignore", json!({"type": "boolean"})),
                ],
                &["entity_id"],
            ),
        ),
        tool(
            "apply_area",
            "Assign graph entities to a room. area is area_id from list_areas or a unique room name/alias. Empty clears. Batch with assignments. Not apply_aliases or apply_house. Needs consent.",
            object(
                &[
                    ("entity_id", str_prop("One entity_id")),
                    ("area", str_prop("area_id, unique room name, or empty to clear")),
                    ("assignments", json!({"type":"array","items":{"type":"object","required":["entity_id","area"],"properties":{"entity_id":{"type":"string"},"area":{"type":"string"}}}})),
                ],
                &[],
            ),
        ),
        tool(
            "apply_speech",
            "Write speech-bank variants for a house rule_id (language + personality + text). replace defaults true. Needs consent.",
            object(
                &[
                    ("rule_id", str_prop("House or seed rule id")),
                    (
                        "variants",
                        json!({"type": "array", "items": {"type": "object", "required": ["language", "personality", "text"], "properties": {"language": {"type": "string"}, "personality": {"type": "string"}, "text": {"type": "string"}}}}),
                    ),
                    ("replace", json!({"type": "boolean", "description": "Replace that rule's variants. Default true."})),
                ],
                &["rule_id"],
            ),
        ),
        tool(
            "auto_configure_klar",
            "Automatically optimize Klar NLU, Klar Voice (EOS, STT/TTS, configurable answer LRU cache), and the built-in Pure-Rust GGUF LLM for the operator's hardware and goal. Profiles: 'turbo' (lowest latency), 'balanced' (recommended all-rounder), 'privacy_local' (100% offline local STT+TTS+Rust LLM), 'low_ram' (Raspberry Pi / light), 'benchmark_auto' (runs real hardware benchmark and activates winners). Needs consent.",
            object(
                &[
                    ("profile", str_prop("turbo, balanced, privacy_local, low_ram, or benchmark_auto")),
                    ("local_llm_model", str_prop("Optional local LLM key: qwen3-0.6b-q4, qwen2.5-0.5b-q4, smollm2-360m-q4, qwen3-1.7b-q4, qwen2.5-1.5b-q4, qwen3-0.6b-onnx, qwen2.5-0.5b-onnx, smollm2-360m-onnx")),
                    ("llm_accelerator", str_prop("Local LLM hardware accelerator: auto, cpu, gpu, npu, or hybrid")),
                    ("download_missing", json!({"type": "boolean", "description": "Queue background download of recommended compact local models if not yet installed."})),
                    ("run_benchmark", json!({"type": "boolean", "description": "Run live hardware STT+TTS+LLM benchmark and apply winners."})),
                    ("tts_cache_max_entries", json!({"type": "integer", "minimum": 16, "maximum": 2048, "description": "Max TTS LRU cache entries."})),
                    ("tts_cache_max_mb", json!({"type": "integer", "minimum": 4, "maximum": 512, "description": "Max TTS LRU cache RAM budget in MB."})),
                    ("tts_cache_ttl_s", json!({"type": "integer", "minimum": 0, "maximum": 604800, "description": "Optional cache TTL in seconds (0 = unlimited)."})),
                ],
                &[],
            ),
        ),
        tool(
            "apply_engine",
            "Patch engine settings (refine, calendar_llm, personality, languages, quiet_ack, nlu_rag, extra_prompt, unit_system, …). languages is Assist packs, not apply_ui.locale. Never URL, token, or model. Needs consent.",
            object(
                &[
                    ("personality", str_prop("default, butler, locker, fuersorglich, party, grantig, sarkastisch, pirat, hippie, gollum, jarvis, custom")),
                    ("mode", str_prop("full or context_only")),
                    ("languages", json!({"type": "array", "items": {"type": "string"}})),
                    ("refine_speech", json!({"type": "boolean"})),
                    ("refine_bands", json!({"type": "array", "items": {"type": "string", "enum": ["status", "command", "prompt", "reject"]}})),
                    ("calendar_llm", json!({"type": "boolean"})),
                    ("quiet_ack", json!({"type": "boolean"})),
                    ("satellite_followup", json!({"type": "boolean"})),
                    ("nlu_rag", json!({"type": "boolean"})),
                    ("allow_llm_tools", json!({"type": "boolean"})),
                    ("confirm_risky_actions", json!({"type": "boolean"})),
                    ("semantic_adapters", json!({"type": "boolean"})),
                    ("support_bundle", json!({"type": "boolean"})),
                    ("support_bundle_raw_text", json!({"type": "boolean"})),
                    ("extra_prompt", str_prop("House rule user line. Empty keeps pack voice.")),
                    ("system_prompt", str_prop("Replaces voice and rules in Assist answers. Empty keeps the pack prompt.")),
                    ("unit_system", str_prop("metric or imperial")),
                    ("custom_voice", str_prop("Voice block when personality is custom.")),
                    ("custom_voice_name", str_prop("Label for the custom voice.")),
                    ("custom_voice_seed", str_prop("Character seed. Traits only refine delivery.")),
                    ("custom_voice_traits", json!({"type": "object"})),
                    (
                        "news_feeds",
                        json!({"type": "array", "items": {"type": "object", "required": ["pack", "url"], "properties": {"pack": {"type": "string"}, "url": {"type": "string"}}}, "description": "Headline RSS URLs, one http(s) address per Assist pack. Not the engine URL."}),
                    ),
                ],
                &[],
            ),
        ),
        tool(
            "apply_ui",
            "Set operator chrome theme to light or dark, or UI locale. Not Assist language (that is apply_engine.languages). Needs consent.",
            object(&[("theme", str_prop("dark or light")), ("locale", str_prop("Operator chrome locale"))], &[]),
        ),
    ]
}

fn apply_house_tool() -> Value {
    tool(
        "apply_house",
        "Upsert house PolicyRule rows by id, or remove overlay ids. Call immediately when asked to create/change/disable a house policy or safety seed (e.g. confirm/block/allow/prefer_entity/prefer_area/reply/script/template/llm for a domain/area/entity/intent). Does not assign rooms — use apply_area. Seed enabled:false turns a seed off; remove lets the compiled seed return. Example: {\"policies\":[{\"id\":\"confirm-living-covers\",\"label\":\"Rollos Wohnzimmer bestätigen\",\"enabled\":true,\"when\":{\"domain\":\"cover\",\"area\":\"wohnzimmer\"},\"effect\":\"confirm\"}]}. Needs consent.",
        object(
            &[
                (
                    "policies",
                    json!({
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["id", "effect"],
                            "properties": {
                                "id": {"type": "string", "description": "Unique slug id (or existing seed id to override/disable)"},
                                "enabled": {"type": "boolean", "description": "Default true; false disables a rule or seed"},
                                "label": {"type": "string", "description": "Short human-readable label"},
                                "when": {
                                    "type": "object",
                                    "properties": {
                                        "intent": {"type": "string"},
                                        "domain": {"type": "string", "description": "HA domain, e.g. cover, lock, light, switch, media_player"},
                                        "area": {"type": "string", "description": "area_id from list_areas (or room name)"},
                                        "entity_id": {"type": "string"},
                                        "floor": {"type": "string", "description": "floor_id from list_floors"},
                                        "name": {"type": "string"},
                                        "phrase": {"type": "string", "description": "Household wording, 4–200 characters"},
                                        "area_wide": {"type": "boolean"}
                                    }
                                },
                                "effect": {"type": "string", "enum": ["confirm", "block", "allow", "prefer_entity", "prefer_area", "reply", "script", "template", "llm"]},
                                "prefer": {"type": "string"},
                                "payload": {"type": "string", "description": "Required for reply/script/template/llm. template: HA Jinja."}
                            }
                        }
                    }),
                ),
                ("remove", json!({"type": "array", "items": {"type": "string"}, "description": "Overlay policy ids to drop"})),
            ],
            &[],
        ),
    )
}

fn tool(name: &str, description: &str, parameters: Value) -> Value {
    json!({"type": "function", "function": {"name": name, "description": description, "parameters": parameters}})
}

fn str_prop(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn object(fields: &[(&str, Value)], required: &[&str]) -> Value {
    let mut properties = serde_json::Map::new();
    for (name, schema) in fields {
        properties.insert((*name).into(), schema.clone());
    }
    json!({"type": "object", "properties": properties, "required": required})
}
