//! Pure heuristics for Lotse chat nudges, short confirmations, and entity-id detection.

pub(super) fn extract_entity_id(text: &str) -> Option<String> {
    const DOMAINS: &[&str] = &[
        "light.",
        "switch.",
        "climate.",
        "cover.",
        "sensor.",
        "binary_sensor.",
        "media_player.",
        "lock.",
        "fan.",
        "vacuum.",
        "scene.",
        "script.",
        "automation.",
        "input_boolean.",
        "todo.",
        "calendar.",
        "weather.",
    ];
    for raw in text.split(|c: char| c.is_whitespace() || matches!(c, '?' | '!' | ',' | ';' | '"' | '\'' | '(' | ')' | '`')) {
        let token = raw.trim_matches('.');
        let low = token.to_lowercase();
        if DOMAINS.iter().any(|p| low.starts_with(p) && low.len() > p.len()) {
            return Some(low);
        }
    }
    None
}

pub(super) fn looks_like_entity_id(text: &str) -> bool {
    extract_entity_id(text).is_some()
}

pub(super) fn is_short_confirm(text: &str) -> bool {
    let clean: String = text
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
        .replace(',', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        clean.as_str(),
        "ja" | "jo"
            | "jup"
            | "ok"
            | "okay"
            | "okey"
            | "mach"
            | "mach das"
            | "tu das"
            | "ja bitte"
            | "ja mach das"
            | "ok mach das"
            | "gerne"
            | "bitte"
            | "klar"
            | "passt"
            | "einverstanden"
            | "weiter"
            | "erlauben"
            | "genehmigen"
            | "bestätigen"
            | "übernehmen"
            | "yes"
            | "yep"
            | "yup"
            | "yes please"
            | "yes do it"
            | "do it"
            | "sure"
            | "go"
            | "allow"
            | "approve"
            | "confirm"
            | "proceed"
            | "oui"
            | "d'accord"
            | "fais-le"
    )
}

pub(super) fn mentions_unmapped_gaps(text: &str) -> bool {
    let low = text.to_lowercase();
    low.contains("zuordnung") || low.contains("unzugeordnet") || low.contains("offen") || low.contains("unmapped") || low.contains("gaps")
}

fn is_meta_tool_listing_question(user_prompt: &str, prior_user_prompts: &[String]) -> bool {
    let check = |s: &str| {
        let low = s.to_lowercase();
        [
            "welche tools",
            "deine tools",
            "alle tools",
            "tool-liste",
            "what tools",
            "which tools",
            "list your tools",
            "welche funktionen",
            "was kannst du",
            "zähle sie auf",
            "zaehle sie auf",
            "liste sie auf",
        ]
        .iter()
        .any(|kw| low.contains(kw))
    };
    if check(user_prompt) {
        return true;
    }
    let u_low = user_prompt.to_lowercase();
    if u_low.contains("nochmal") || u_low.contains("verschwunden") || u_low.contains("again") {
        return prior_user_prompts.iter().rev().take(4).any(|p| check(p));
    }
    false
}

pub(super) fn should_nudge_action(user_prompt: &str, prose: &str, prev_assistant: &str, prior_user_prompts: &[String]) -> bool {
    // Never nudge when the operator is simply asking which tools Lotse has (avoids wiping streamed tool lists).
    if is_meta_tool_listing_question(user_prompt, prior_user_prompts) {
        return false;
    }
    let p_low = prose.to_lowercase();
    let u_low = user_prompt.to_lowercase();

    // If the operator confirmed a previous announcement ("ja", "ok", "mach das") and the model still produced no tool call, nudge!
    if is_short_confirm(user_prompt) && !prev_assistant.trim().is_empty() {
        let prev_low = prev_assistant.to_lowercase();
        let prev_announced = [
            "ich liste dir",
            "ich zähle dir",
            "ich kann dir die",
            "ich zeige dir",
            "ich suche",
            "ich prüfe",
            "ich schaue",
            "ich hole",
            "ich rufe",
            "möchtest du",
            "soll ich",
            "i can list",
            "i will list",
            "i'll search",
            "i will search",
            "let me search",
            "let me check",
        ]
        .iter()
        .any(|kw| prev_low.contains(kw));
        if prev_announced {
            return true;
        }
    }

    let mentioned_tool = [
        "apply_house",
        "apply_phrases",
        "apply_lexicon",
        "apply_match",
        "apply_area",
        "apply_aliases",
        "apply_entity",
        "apply_ui",
        "apply_engine",
        "apply_speech",
        "try_sentence",
        "search_house",
        "get_entity",
        "trainer_tool:",
    ]
    .iter()
    .any(|name| p_low.contains(name));
    if mentioned_tool {
        return true;
    }
    // If the operator explicitly asks about an entity_id (e.g. "light.esszimmer?"), always verify via get_entity / search_house.
    if looks_like_entity_id(user_prompt) {
        return true;
    }
    // If the model denies a device/light exists or only announces a read action without calling a tool this turn, nudge it to run live.
    let guessed_or_announced_read = [
        "ich sehe keine",
        "ich habe keine",
        "keine geräte gefunden",
        "zugeordnet sind:",
        "es gibt kein",
        "i don't see any",
        "no devices found",
        "lass mich das überprüfen",
        "ich liste dir",
        "ich zähle dir",
        "ich kann dir die aktuellen",
        "ich kann die aktuelle temperatur",
        "ich zeige dir die",
        "ich suche ",
        "ich prüfe ",
        "ich checke ",
        "ich hole ",
        "ich schaue nach",
        "i will list the",
        "let me list",
        "i'll search",
        "i will search",
        "let me search",
        "let me check",
    ]
    .iter()
    .any(|kw| p_low.contains(kw));
    if guessed_or_announced_read {
        return true;
    }
    let user_asked_action = [
        "erstell",
        "leg ",
        "lege ",
        "füg",
        "fueg",
        "hinzufüg",
        "hinzufueg",
        "speicher",
        "aktivier",
        "deaktivier",
        "schalt",
        "stell ",
        "stelle ",
        "warum funktioniert",
        "warum geht",
        "teste ",
        "test ",
        "add ",
        "create ",
        "disable ",
        "enable ",
    ]
    .iter()
    .any(|kw| u_low.contains(kw));
    if !user_asked_action {
        return false;
    }
    let deferred = [
        "ich werde",
        "benötige ich mehr kontext",
        "brauche ich mehr kontext",
        "wird über",
        "kann ich für dich",
        "kann ich das hinzufügen",
        "i will add",
        "i will create",
        "i need more context",
    ]
    .iter()
    .any(|kw| p_low.contains(kw));
    deferred
}
