//! Read-only Lotse tools. Each payload carries a `view` the operator UI renders.

use super::args::arg_str;
use crate::home::expose::assist_visible;
use crate::home::gaps::open_leftover;
use crate::home::overlay::load_overlay;
use crate::io::health;
use crate::io::limits::MAX_PARSE_CHARS;
use crate::io::state::AppState;
use crate::lang::bound_catalog;
use crate::nlu::parse_with_controls;
use serde_json::{json, Value};

pub fn with_view(view: &str, mut value: Value) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.insert("view".into(), json!(view));
    }
    value
}

pub fn explain_klar(args: &Value) -> Result<Value, String> {
    let topic = args.get("topic").and_then(Value::as_str).unwrap_or("architecture");
    let lang = args.get("language").and_then(Value::as_str).unwrap_or("en").to_lowercase();
    let de = lang.starts_with("de");
    match (topic, de) {
        ("setup", true) => Ok(with_view(
            "guide",
            json!({
                "title": "Einrichtung im Haushalt",
                "steps": [
                    {"id": "install", "label": "HACS + Engine", "hint": "Gleiche CalVer-Version, ein Engine-Host, POST /api/v2/parse."},
                    {"id": "expose", "label": "Geräte freigeben", "hint": "Assist muss die Entität sehen, sonst kann Klar sie nicht steuern."},
                    {"id": "pipeline", "label": "Pipeline", "hint": "Konversations-Engine = Klar NLU. Kein HA-LLM-Agent als Engine."},
                    {"id": "lab", "label": "Fünf Sätze testen", "hint": "Das Labor nutzt denselben Pfad wie Assist für deine eingestellte Sprache."},
                    {"id": "map", "label": "Haus-Zuordnung", "hint": "Aliase und Räume liegen als Overlay über HA; HA bleibt die Geräte-Datenbank."}
                ]
            }),
        )),
        ("setup", false) => Ok(with_view(
            "guide",
            json!({
                "title": "Household path",
                "steps": [
                    {"id": "install", "label": "HACS + engine", "hint": "Same CalVer. One engine host. POST /api/v2/parse."},
                    {"id": "expose", "label": "Expose devices", "hint": "Assist must see the entity or Klar cannot steer it."},
                    {"id": "pipeline", "label": "Pipeline", "hint": "Conversation engine = Klar NLU. Never an HA LLM agent."},
                    {"id": "lab", "label": "Five sentences", "hint": "Lab is the Assist path for the pinned language."},
                    {"id": "map", "label": "House mapping", "hint": "Aliases and rooms sit on HA names. HA stays the database."}
                ]
            }),
        )),
        ("tradeoffs", true) => Ok(with_view(
            "guide",
            json!({
                "title": "Stärken & Grenzen",
                "steps": [
                    {"id": "pro-local", "label": "Lokales Parsing", "hint": "nlu::parse braucht kein Modell. Dein Haus läuft auch ohne LLM weiter."},
                    {"id": "pro-lanes", "label": "Klare Spuren", "hint": "Match, Sprache und Haus sind transparente Overlays mit Rückgängig."},
                    {"id": "con-slang", "label": "Neuer Slang", "hint": "Braucht einen Lexikon-Eintrag oder ein eigenes Satzmuster — Klar erfindet keine Matcher."},
                    {"id": "con-expose", "label": "Nicht freigegeben wirkt unsichtbar", "hint": "Allgemeine Wörter in Räumen mit mehreren Lichtern fragen nach; versteckte Entitäten werden nie gebunden."}
                ]
            }),
        )),
        ("tradeoffs", false) => Ok(with_view(
            "guide",
            json!({
                "title": "Trade-offs",
                "steps": [
                    {"id": "pro-local", "label": "Local parse", "hint": "nlu::parse has no model. The house still works if the LLM is down."},
                    {"id": "pro-lanes", "label": "Visible lanes", "hint": "Match, language, and house are overlays you can see and roll back."},
                    {"id": "con-slang", "label": "New slang", "hint": "Needs a lexicon token or a custom sentence. Klar will not invent matchers."},
                    {"id": "con-expose", "label": "Unexposed looks missing", "hint": "Generic words in a multi-light room clarify. Hidden entities never bind."}
                ]
            }),
        )),
        ("llm", true) => Ok(with_view(
            "guide",
            json!({
                "title": "Engine-LLM",
                "steps": [
                    {"id": "one", "label": "Ein Endpunkt", "hint": "Wird nur in den Einstellungen gepflegt. Assist-Chat, Verfeinerung, Kalender und Lotse teilen ihn."},
                    {"id": "refine", "label": "Verfeinerung", "hint": "Formuliert Klars eigene Antwort natürlicher um — keine zweite NLU-Engine."},
                    {"id": "tools", "label": "Assist-Tools", "hint": "Standardmäßig aus. Wenn an, nur nach Klar-Parse bei chat/reject."},
                    {"id": "think", "label": "Thinking-Modelle", "hint": "Thinking auslassen, sonst füllt Gemma reasoning_content und lässt die Antwort leer."}
                ]
            }),
        )),
        ("llm", false) => Ok(with_view(
            "guide",
            json!({
                "title": "Engine LLM",
                "steps": [
                    {"id": "one", "label": "One endpoint", "hint": "Settings only. Assist chat, refine, calendar, and Lotse share it."},
                    {"id": "refine", "label": "Refine", "hint": "Restyles speech Klar already produced. Not a second engine."},
                    {"id": "tools", "label": "Assist tools", "hint": "Off by default. If on, only after Klar parse on chat/reject."},
                    {"id": "think", "label": "Thinking models", "hint": "Leave thinking off or Gemma fills reasoning_content and leaves content empty."}
                ]
            }),
        )),
        (_, true) => Ok(with_view(
            "architecture",
            json!({
                "title": "Ein Satz, drei Spuren",
                "steps": [
                    {"id": "match", "label": "Match", "hint": "Kompilierter Katalog der 24 Matcher (PolicyIds). Overlays aktivieren oder ordnen sie neu — keine neuen IDs."},
                    {"id": "language", "label": "Sprache", "hint": "Sprachpaket-Lexikon, No-Code-Satzmuster, Slang-Overlay und Sicherheits-Seeds."},
                    {"id": "house", "label": "Haus", "hint": "Regeln, Räume und Aliase für dein Zuhause. Die erste passende Hausregel gewinnt vor einem Seed."}
                ]
            }),
        )),
        (_, false) => Ok(with_view(
            "architecture",
            json!({
                "title": "One sentence, three lanes",
                "steps": [
                    {"id": "match", "label": "Match", "hint": "Compiled PolicyId catalog. Overlay may enable or reorder. No new ids."},
                    {"id": "language", "label": "Language", "hint": "Pack lexicon, slang overlay, and govern seeds shipped with every pack."},
                    {"id": "house", "label": "House", "hint": "This graph's rules and aliases. First house hit wins over a seed."}
                ]
            }),
        )),
    }
}

pub async fn try_sentence(state: &AppState, args: &Value) -> Result<Value, String> {
    let text = arg_str(args, "text")?;
    if text.chars().count() > MAX_PARSE_CHARS {
        return Err("text too long".into());
    }
    let conversation_id = args.get("conversation_id").and_then(Value::as_str).filter(|item| !item.is_empty());
    if conversation_id.is_some_and(|id| !crate::session::valid_id(id)) {
        return Err("conversation_id is too long or has control characters".into());
    }
    let mut settings = state.settings.lock().await.clone();
    if let Some(language) = args.get("language").and_then(Value::as_str).filter(|item| !item.is_empty()) {
        settings.languages = vec![language.to_string()];
    }
    if let Some(nlu_rag) = args.get("nlu_rag").and_then(Value::as_bool) {
        settings.nlu_rag = nlu_rag;
    }
    let policies = state.policies.lock().await.clone();
    let match_controls = state.match_controls.lock().await.clone();
    let speech_bank = state.speech_bank.lock().await.clone();
    let custom = state.custom.lock().await.clone();
    let home = state.home.snapshot().await;
    if let Some(area) = args.get("preferred_area").and_then(Value::as_str) {
        let area = area.trim();
        if !area.is_empty() && (area.len() > 128 || !home.areas.iter().any(|record| record.area_id == area)) {
            return Err("preferred_area is not on the graph".into());
        }
    }
    // Lab-only dry run: never take/put a real Assist session (S-25).
    let mut session = crate::session::Session::new();
    if let Some(area) = args.get("preferred_area").and_then(Value::as_str) {
        let area = area.trim();
        session.preferred_area = if area.is_empty() { None } else { Some(area.to_string()) };
    }
    let outcome = parse_with_controls(text, &home, &mut session, &custom, &settings, &policies, &speech_bank, &match_controls);
    Ok(with_view(
        "path",
        json!({
            "text": text,
            "speech": outcome.speech,
            "policy_trace": outcome.policy_trace,
            "conversation_id": conversation_id,
            "preferred_area": args.get("preferred_area").and_then(Value::as_str),
            "nlu_rag": settings.nlu_rag,
        }),
    ))
}

pub async fn list_areas(state: &AppState) -> Result<Value, String> {
    let home = state.home.snapshot().await;
    let areas: Vec<Value> =
        home.areas.iter().map(|area| json!({"area_id": area.area_id, "name": area.name, "floor": area.floor_id})).collect();
    Ok(with_view("areas", json!({ "areas": areas })))
}

pub async fn list_floors(state: &AppState) -> Result<Value, String> {
    let home = state.home.snapshot().await;
    let floors: Vec<Value> = home
        .floors
        .iter()
        .map(|floor| {
            let areas: Vec<Value> =
                home.areas_on_floor(&floor.floor_id).map(|area| json!({"area_id": area.area_id, "name": area.name})).collect();
            json!({"floor_id": floor.floor_id, "name": floor.name, "aliases": floor.aliases, "areas": areas})
        })
        .collect();
    Ok(with_view("floors", json!({ "floors": floors })))
}

pub async fn count_house(state: &AppState) -> Result<Value, String> {
    let settings = state.settings.lock().await.clone();
    let home = state.home.snapshot().await;
    let dismissed = load_overlay(&state.data_dir).ui.dismissed;
    let open = open_leftover(&home, &bound_catalog(&settings), &dismissed);
    let missing_area_count = open.iter().filter(|e| e.area.is_none()).count();
    let weak_name_count = open.len().saturating_sub(missing_area_count);
    let assist_exposed = home.entities.iter().filter(|entity| assist_visible(entity, &home)).count();
    Ok(with_view(
        "counts",
        json!({
            "entities": home.entities.len(),
            "assist_exposed": assist_exposed,
            "areas": home.areas.len(),
            "floors": home.floors.len(),
            "leftover": open.len(),
            "missing_area_count": missing_area_count,
            "weak_name_count": weak_name_count,
        }),
    ))
}

pub async fn list_phrases(state: &AppState) -> Result<Value, String> {
    let custom = state.custom.lock().await.clone();
    let phrases: Vec<Value> = custom.into_iter().take(32).map(|row| json!({"phrase": row.phrase, "intent": row.intent})).collect();
    Ok(with_view("phrases", json!({ "phrases": phrases })))
}

pub async fn get_health(state: &AppState) -> Result<Value, String> {
    let snap = health::snapshot(state).await;
    let settings = state.settings.lock().await.clone();
    let home = state.home.snapshot().await;
    let dismissed = load_overlay(&state.data_dir).ui.dismissed;
    let leftover_count = open_leftover(&home, &bound_catalog(&settings), &dismissed).len();
    let assist_exposed = home.entities.iter().filter(|entity| assist_visible(entity, &home)).count();
    let turns = state.journal.list();
    let mut execute = 0usize;
    let mut confirm = 0usize;
    let mut clarify = 0usize;
    let mut reject = 0usize;
    let mut chat = 0usize;
    for turn in &turns {
        match turn.decision.as_str() {
            "execute" => execute += 1,
            "confirm" => confirm += 1,
            "clarify" => clarify += 1,
            "reject" => reject += 1,
            "chat" => chat += 1,
            _ => {}
        }
    }
    Ok(with_view(
        "health",
        json!({
            "ok": snap.ok,
            "version": snap.version,
            "sha": snap.sha,
            "home_source": snap.home.source,
            "home_age_secs": snap.home.age_secs,
            "entities": home.entities.len(),
            "assist_exposed": assist_exposed,
            "areas": home.areas.len(),
            "floors": home.floors.len(),
            "leftover": leftover_count,
            "overlay_status": snap.overlay.status,
            "wyoming_listening": snap.wyoming.listening,
            "llm_configured": snap.llm.configured,
            "llm_model": snap.llm.model,
            "languages": settings.languages,
            "journal_total": turns.len(),
            "journal_decisions": {
                "execute": execute,
                "confirm": confirm,
                "clarify": clarify,
                "reject": reject,
                "chat": chat,
            },
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;

    #[test]
    fn explain_klar_sets_view() {
        let architecture = explain_klar(&json!({})).unwrap();
        assert_eq!(architecture["view"], "architecture");
        let setup = explain_klar(&json!({"topic":"setup"})).unwrap();
        assert_eq!(setup["view"], "guide");
        assert!(setup["steps"].as_array().unwrap().len() >= 4);
    }

    #[tokio::test]
    async fn try_sentence_returns_path_view() {
        let scratch = TestDir::new("lotse-read");
        let dir = scratch.path().to_path_buf();
        let state = crate::io::state::AppState::new(
            crate::home::LoadedHome {
                graph: crate::home::default_home(),
                settings: crate::types::Settings::pinned("de"),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        let out = try_sentence(&state, &json!({"text":"licht wohnzimmer an"})).await.unwrap();
        assert_eq!(out["view"], "path");
        assert!(!out["speech"].as_str().unwrap_or("").is_empty() || out.get("policy_trace").is_some());
        let sat = try_sentence(&state, &json!({"text":"aus","preferred_area":"wohnzimmer","conversation_id":"lotse-sat","nlu_rag":true}))
            .await
            .unwrap();
        assert_eq!(sat["preferred_area"], "wohnzimmer");
        assert_eq!(sat["nlu_rag"], true);
        // Throwaway session: preferred_area must not land on the live store (S-25).
        let session = state.sessions.lock().await.take(Some("lotse-sat"));
        assert!(session.preferred_area.is_none());
        assert!(try_sentence(&state, &json!({"text":"aus","preferred_area":"keller"})).await.is_err());
    }

    #[tokio::test]
    async fn try_sentence_leaves_open_confirm_untouched() {
        use crate::types::{Intent, IntentPlan};
        let scratch = TestDir::new("lotse-confirm");
        let state = crate::io::state::AppState::new(
            crate::home::LoadedHome {
                graph: crate::home::default_home(),
                settings: crate::types::Settings::pinned("de"),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            scratch.path().to_path_buf(),
            None,
        );
        {
            let mut sessions = state.sessions.lock().await;
            let mut asked = sessions.take(Some("door"));
            let plan = IntentPlan::from_intents(vec![Intent::new("HassTurnOff").with("entity_id", "lock.front")], 1.0, &[]);
            assert!(asked.set_confirm("candidate".into(), plan, "Really?".into()));
            sessions.put(asked);
        }
        let _ = try_sentence(&state, &json!({"text":"ja","conversation_id":"door"})).await.unwrap();
        let after = state.sessions.lock().await.take(Some("door"));
        assert!(after.pending_confirm().is_some(), "open Assist confirm must survive try_sentence");
    }
}
