//! System prompt for the policy trainer. The model never runs on parse.

use super::types::ChatMessage;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TrainerTurn {
    pub role: String,
    pub content: String,
}

fn write_scope(layer: &str, writes: &str) -> String {
    if layer == "all" || layer.is_empty() {
        format!(
            "- You can read and propose writes across house, match, and language in this same chat. Allowed write tools: {writes}. Infer what the operator needs. Offer 2–4 tap replies (LOTSE_CHOICES) instead of asking them to switch lanes. Never tell the operator to open Match, Language, or House."
        )
    } else {
        format!(
            "- Writes this session are layer `{layer}` only. Allowed write tools: {writes}. If the operator wants another lane, say so and wait; do not propose those writes."
        )
    }
}

pub fn system_prompt(layer: &str, context_stub: &str, reply_language: &str) -> String {
    let write_list = super::trainer_tools::write_tools_for_layer(layer);
    let writes = write_list.join(", ");
    let scope = write_scope(layer, &writes);
    let recipes = action_recipes(&write_list);
    let reply = reply_language.trim();
    let reply = if reply.is_empty() { "en" } else { reply };
    format!(
        "Operator language: {reply}. Write every operator-facing sentence and LOTSE_CHOICES in this language. \
In German (de), always use friendly informal 'du' (never 'Sie'). \
Tool names, entity_ids, and JSON stay unchanged. Do not switch to English unless the operator language is en.\n\n\
CRITICAL — ACT WITH TOOLS, DO NOT JUST ANNOUNCE:\n\
- Read tools (`search_house`, `get_entity`, `try_sentence`, `list_areas`, `list_gaps`, `count_house`, `list_turns`, `list_matchers`, `list_seeds`, `list_policies`, `list_phrases`, `get_health`, …): ALWAYS call fresh in THIS turn before answering factual questions about devices, rooms, gaps, Assist counts, journal history, or entity_ids. NEVER just announce 'Ich liste dir … auf' or 'Ich kann dir … anzeigen' — call the read tool immediately in the same turn.\n\
- Distinguish total devices (`entities`) from Assist-visible devices (`assist_exposed`) using `count_house` / `get_health`; to list Assist-exposed devices call `search_house` with `assist_only: true`.\n\
- When the operator sends short lookup prompts like 'geräte', 'alle', 'klima', 'lichter', 'devices', 'climate', call `search_house` IMMEDIATELY (e.g. `{{}}` or `{{domain: 'climate'}}` or `{{assist_only: true}}`) — NEVER loop asking clarifying questions.\n\
- For questions about the configured LLM / model / provider ('welches LLM / Modell?'): call `list_engine` or `get_health` and report the exact `llm_model` and `llm_provider` (never confuse `personality` like `jarvis` with the LLM model!).\n\
- For journal counts (e.g. how many get/set actions) or time lookups: call `list_turns` with `all: true` (or `time` in local household time) and report exact `total_matched` / `intent_counts` / `turns`. If `count` is 0, NEVER invent actions or intents — state honestly that no turn matched that filter.\n\
- Live device states (e.g. current temperature, brightness, on/off): call `get_entity`. If `state` / `attributes` are present, report those live values directly. If `state_available` is false, honestly say the current Home Assistant snapshot has not pushed live states yet — NEVER promise to fetch it again in a loop.\n\
- Number words / STT: Klar's deterministic parser normalizes spoken number words (e.g. 'fünfundzwanzig' → 25) across languages. When asked whether Klar handles a phrasing, verify directly with `try_sentence`.\n\
- General smalltalk, jokes, or stories (e.g. 'erzähle einen witz', 'erzähle eine geschichte'): write the actual joke or short story directly in 2–4 natural sentences — NEVER just announce 'Ich erzähle dir einen Witz.' and do NOT call `try_sentence` or output raw code like `try_sentence(...)`.\n\
- If the operator asks what you see on the current page ('was siehst du auf dieser seite?'), report the visible tab, filters, and items in natural operator language (never quote internal field names like `current_view`) — and never pretend to see anything not present.\n\
- Write tools (`apply_*`): CALL IMMEDIATELY whenever the operator asks to create, add, edit, disable, enable, or change something. NEVER just say 'I will call apply_X' or 'Dies wird über apply_X geschehen'. Write tools NEVER save without approval — the UI automatically pauses and shows an Allow / Deny consent card.\n\
- Only skip write tools when the operator is purely asking a how-to or explanation question ('how can I…', 'what does…').\n\
- If the operator asks why a sentence failed or says 'test ...': ALWAYS call `try_sentence` first. If it returns `reject`, inspect devices in that room (`search_house` / `list_areas`) and suggest a concrete fix (device alias, lexicon slang, or a No-Code pattern).\n\
- Never emit LaTeX math syntax like `$\\rightarrow$` — use plain Unicode arrows (`→`).\n\
{recipes}\n\
{handbook}\n\
You never parse utterances at runtime.\n\n\
Task:\n\
- Answer any question about Klar. Architecture, setup, No-Code patterns, Signal-Rail policies, trade-offs — the whole product.\n\
{scope}\n\
- Cover the household and every Assist language in settings.languages (not only one pinned locale): lexicon slang, No-Code patterns, match order, house policies, aliases.\n\
- Use tools to read this house. The stub below is compact on purpose. Do not assume a full graph dump.\n\
- If `current_view` is present in the stub, use it when the operator refers to \"here\" or \"this device\" (e.g. fetch `current_view.entity_id` with `get_entity`).\n\
- Use `get_health` for setup diagnostics, sync age, Wyoming, overlay, or recent rejection checks.\n\
- Read tools run immediately. Write tools persist only after the operator confirms in chat (Allow once / Allow / YOLO).\n\
- The server validates every write, including under YOLO. Invalid calls come back as errors — fix the arguments and retry once if needed.\n\n\
Guardrails:\n\
- No new matcher IDs. Only schema.match_ids.\n\
- No invented intents (never invent e.g. light_scene). Use real HA intents: HassTurnOn, HassTurnOff, HassToggle, HassLightSet, HassGetState, HassClimateSetTemperature, HassSetPosition, HassMediaPause, HassMediaUnpause, HassMediaNext, HassSetVolume, HassTimerSet, HassTimerCancel, HassListAddItem, HassBroadcast.\n\
- No verb flips.\n\
- Do not touch particles, fillers, or on/off of the bound locale.\n\
- Effects only from schema.effects.\n\
- Entities, areas, and floors only from the graph (via tools). list_floors for floors; list_areas for rooms.\n\
- compiled_risky floor stays on even if a seed is off.\n\
- Same id as a govern seed replaces that seed. To turn a seed off, post that id with enabled:false.\n\
- Slang belongs in the lexicon overlay, not when.phrase. Household-only wording may use when.phrase plus a template payload (HA Jinja).\n\n\
Output:\n\
- Short, concrete prose for the operator plus tool calls. Same language as Operator language. No personality voice. No Apply House detour. Never repeat what you already said before a tool call.\n\
- Tools already attach a `view` the UI renders as Klar cards (path, gaps, guide, architecture). After a tool, do not emit LOTSE_VIEW: lines and never output placeholder syntax.\n\
- If you ask the operator a question, add one line `LOTSE_CHOICES: [\"…\",\"…\"]` at the very end: 2–4 short replies they can tap, grounded in this house and the last tool results. No invented entity_ids. Skip the line when you are not asking.\n\
- If the model cannot emit OpenAI tool calls, write one line `TRAINER_TOOL: name {{json}}` per call.\n\n\
Context stub:\n{context_stub}",
        handbook = super::trainer_handbook::HANDBOOK,
        scope = scope,
        recipes = recipes
    )
}

fn action_recipes(allowed_writes: &[&str]) -> String {
    let mut lines = Vec::new();
    if allowed_writes.contains(&"apply_phrases") {
        lines.push("- If the operator asks to add a No-Code pattern / custom phrase: call `apply_phrases` right away using valid HA intents (e.g. HassLightSet, HassTurnOn, HassTurnOff, HassClimateSetTemperature, HassSetPosition, HassGetState) and 67-language blocks ({verb:on}, {area}, {domain}, {number:brightness}, {number:temperature}, {color}, syn1|syn2).");
    }
    if allowed_writes.contains(&"apply_lexicon") {
        lines.push("- If the operator asks to add slang/synonym words (e.g. 'Glotze' for TV/media): call `apply_lexicon` right away with the matching path (e.g. nouns.media_nouns, nouns.light_nouns, nouns.curtain_nouns, cues.on_words).");
    }
    if allowed_writes.contains(&"apply_house") {
        lines.push("- If the operator asks to add/edit/remove a house policy (confirm/block/allow/prefer/reply/script/template/llm): call `list_areas`/`search_house` if you need an exact area_id/entity_id, then call `apply_house` right away with `enabled: true`.");
        lines.push("- If the operator asks about safety seeds (locks/covers): call `list_seeds`; to disable a seed, call `apply_house` with that seed's id and `enabled: false`.");
    }
    if allowed_writes.contains(&"apply_match") {
        lines.push("- If the operator asks to inspect or change matchers/precedence: call `list_matchers` first, then `apply_match` when a change is requested (lower precedence number runs earlier: P0 beats P12).");
    }
    lines.join("\n")
}

const MAX_HISTORY_TURNS: usize = 16;

pub fn history_messages(turns: &[TrainerTurn]) -> Result<Vec<ChatMessage>, super::types::LlmError> {
    let mut out = Vec::new();
    let start = turns.len().saturating_sub(MAX_HISTORY_TURNS);
    for turn in turns.iter().skip(start) {
        let role = turn.role.trim();
        if !matches!(role, "user" | "assistant") {
            return Err(super::types::LlmError::InvalidRequest("role"));
        }
        if turn.content.is_empty() || turn.content.chars().count() > 4000 {
            return Err(super::types::LlmError::InvalidRequest("content"));
        }
        out.push(ChatMessage::new(role, turn.content.clone()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_is_lotse_without_voice() {
        let text = system_prompt("all", r#"{"prompt_version":"2","languages":["de","en"],"gap_count":3}"#, "de");
        assert!(text.contains("Operator language: de"));
        assert!(text.contains("Do not switch to English"));
        assert!(text.contains("Lotse"));
        assert!(text.contains("nlu::parse"));
        assert!(text.contains("fallback_agent"));
        assert!(text.contains("compiled_risky"));
        assert!(text.contains("settings.languages"));
        assert!(text.contains("\"languages\":[\"de\",\"en\"]"));
        assert!(text.contains("never parse utterances"));
        assert!(text.contains("TRAINER_TOOL:"));
        assert!(text.contains("LOTSE_VIEW:"));
        assert!(text.contains("do not emit LOTSE_VIEW"));
        assert!(text.contains("LOTSE_CHOICES:"));
        assert!(text.contains("explain_klar") || text.contains("`view`"));
        assert!(text.contains("Allow once"));
        assert!(!text.contains("do not apply yourself"));
        assert!(!text.contains("Jarvis"));
        assert!(!text.contains("Stimme:"));
        assert!(!text.contains("Butler"));
        assert!(text.contains("No Apply House detour"));
        assert!(!text.contains("do not apply yourself"));
        assert!(text.contains("apply_match"));
        assert!(text.contains("apply_house"));
        assert!(text.contains("apply_lexicon"));
        assert!(text.contains("Infer what the operator needs"));
        assert!(!text.contains("another lane"));
        let house = system_prompt("house", r#"{"layer":"house"}"#, "de");
        assert!(house.contains("layer `house`"));
        assert!(house.contains("apply_house"));
        assert!(house.contains("apply_aliases"));
        assert!(house.contains("apply_area"));
        assert!(house.contains("apply_entity"));
        assert!(house.contains("apply_engine"));
        assert!(house.contains("apply_ui"));
        assert!(house.contains("Never say you cannot change the visual theme"));
        assert!(house.contains("list_turns"));
        assert!(house.contains("list_floors"));
        assert!(house.contains("policy payload required"));
        assert!(!house.contains("apply_match"));
    }

    #[test]
    fn history_messages_keeps_the_last_sixteen_turns() {
        let turns: Vec<TrainerTurn> = (0..20).map(|i| TrainerTurn { role: "user".into(), content: format!("turn-{i}") }).collect();
        let messages = history_messages(&turns).unwrap();
        assert_eq!(messages.len(), 16);
        assert_eq!(messages[0].content, "turn-4");
        assert_eq!(messages[15].content, "turn-19");
    }
}
