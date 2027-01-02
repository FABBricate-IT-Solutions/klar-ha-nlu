//! Trainer tool handlers. Writes merge and always validate first.

use super::args::{arg_str, string_list};
use super::reads::with_view;
use super::validate::validate_args;
use super::{
    auto_config as trainer_auto_config, entity as trainer_entity, house as trainer_house, phrases as trainer_phrases,
    reads as trainer_reads, settings as trainer_settings, turns as trainer_turns,
};
use crate::home::overlay::load_overlay;
use crate::io::lang_api::persist_language_overlay;
use crate::io::state::AppState;
use crate::lang::{is_lexicon_path, lexicon_set_paths, LanguageOverlay};
use crate::parse::{match_catalog, sanitize_match_controls};
use crate::types::MatchControl;
use serde_json::{json, Value};

/// Strips leaked Gemma-4 special function-call delimiters (e.g. `<|"|>e2b<|"|>`)
/// from string values in tool arguments before dispatching.
fn sanitize_tool_args(val: &Value) -> Value {
    match val {
        Value::String(s) => {
            if s.contains("<|") {
                let cleaned =
                    s.replace("<|\"|>", "").replace("<|call|>", "").replace("<|turn|>", "").replace("<|thought|>", "").trim().to_string();
                Value::String(cleaned)
            } else {
                val.clone()
            }
        }
        Value::Array(arr) => Value::Array(arr.iter().map(sanitize_tool_args).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), sanitize_tool_args(v))).collect()),
        _ => val.clone(),
    }
}

pub async fn dispatch(state: &AppState, name: &str, args: &Value) -> Result<Value, String> {
    let cleaned = sanitize_tool_args(args);
    let args = &cleaned;
    match name {
        "list_languages" => Ok(with_view("languages", json!({ "languages": state.settings.lock().await.languages }))),
        "search_house" => trainer_entity::search_house(state, args).await,
        "get_entity" => trainer_entity::get_entity(state, args).await,
        "list_lexicon_paths" => Ok(with_view("lexicon", json!({ "paths": lexicon_set_paths() }))),
        "get_lexicon" => get_lexicon(state, args).await,
        "list_matchers" => list_matchers(state).await,
        "list_policies" => Ok(with_view("policies", json!({ "policies": state.policies.lock().await.clone() }))),
        "list_seeds" => trainer_house::list_seeds(state).await,
        "list_speech" => trainer_house::list_speech(state).await,
        "list_gaps" => trainer_entity::list_gaps(state, args).await,
        "validate_proposal" => validate_args(state, args).await,
        "explain_klar" => {
            let mut localized = args.clone();
            if localized.get("language").and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
                let fallback = state.settings.lock().await.languages.first().cloned().unwrap_or_else(|| "en".into());
                if let Some(obj) = localized.as_object_mut() {
                    obj.insert("language".into(), json!(fallback));
                }
            }
            trainer_reads::explain_klar(&localized)
        }
        "try_sentence" => trainer_reads::try_sentence(state, args).await,
        "list_areas" => trainer_reads::list_areas(state).await,
        "list_floors" => trainer_reads::list_floors(state).await,
        "count_house" => trainer_reads::count_house(state).await,
        "list_engine" => trainer_settings::list_engine(state).await,
        "list_phrases" => trainer_reads::list_phrases(state).await,
        "list_turns" => trainer_turns::list_turns(state, args).await,
        "get_health" => trainer_reads::get_health(state).await,
        "inspect_voice_and_llm" => trainer_auto_config::inspect_voice_and_llm(state).await,
        "apply_lexicon" => apply_lexicon(state, args).await,
        "apply_phrases" => trainer_phrases::apply_phrases(state, args).await,
        "apply_match" => apply_match(state, args).await,
        "apply_house" => trainer_house::apply_house(state, args).await,
        "apply_aliases" => apply_aliases(state, args).await,
        "apply_entity" => trainer_entity::apply_entity(state, args).await,
        "apply_area" => apply_area(state, args).await,
        "apply_speech" => trainer_house::apply_speech(state, args).await,
        "apply_engine" => trainer_settings::apply_engine(state, args).await,
        "apply_ui" => trainer_settings::apply_ui(state, args).await,
        "auto_configure_klar" => trainer_auto_config::apply_auto_configure(state, args).await,
        _ => Err(format!("unknown tool {name}")),
    }
}

pub async fn preview_write(state: &AppState, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "apply_lexicon" => {
            let proposal = lexicon_proposal(state, args).await?;
            validate_args(state, &proposal).await
        }
        "apply_phrases" => trainer_phrases::preview_phrases(state, args).await,
        "apply_match" => {
            let controls = normalized_match_controls(state, args).await?;
            let body = json!({ "layer": "match", "match_controls": controls });
            validate_args(state, &body).await
        }
        "apply_house" => trainer_house::preview_house(state, args).await,
        "apply_aliases" => preview_aliases(state, args).await,
        "apply_entity" => trainer_entity::preview_entity(state, args).await,
        "apply_area" => {
            let assigned = resolve_area_rows(state, args).await?;
            Ok(json!({"ok": true, "errors": [], "warnings": [], "dry_run": [], "assigned": assigned}))
        }
        "apply_speech" => trainer_house::preview_speech(state, args).await,
        "apply_engine" => {
            let settings = state.settings.lock().await.clone();
            trainer_settings::preview_engine(&settings, args)
        }
        "apply_ui" => {
            let ui = crate::home::overlay::load_overlay(&state.data_dir).ui;
            trainer_settings::preview_ui(&ui.theme, &ui.locale, args)
        }
        "auto_configure_klar" => trainer_auto_config::preview_auto_configure(state, args),
        _ => Err(format!("{name} is not a write tool")),
    }
}

pub fn write_summary(name: &str, args: &Value) -> String {
    match name {
        "apply_lexicon" => {
            let path = args.get("path").and_then(Value::as_str).unwrap_or("?");
            let add = string_list(args, "add");
            let remove = string_list(args, "remove");
            let mut parts = Vec::new();
            if !add.is_empty() {
                parts.push(format!("+[{}]", preview_items(&add, 4)));
            }
            if !remove.is_empty() {
                parts.push(format!("−[{}]", preview_items(&remove, 4)));
            }
            format!("lexicon {path} {}", parts.join(" ")).trim().to_string()
        }
        "apply_phrases" => {
            let mut added: Vec<String> = match args.get("add") {
                Some(Value::Array(rows)) => rows.iter().filter_map(|r| r.get("phrase").and_then(Value::as_str).map(String::from)).collect(),
                Some(Value::Object(obj)) => obj.get("phrase").and_then(Value::as_str).map(|p| vec![p.to_string()]).unwrap_or_default(),
                _ => Vec::new(),
            };
            if added.is_empty() {
                if let Some(p) = args.get("phrase").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    added.push(p.to_string());
                }
            }
            let removed = string_list(args, "remove");
            let mut parts = Vec::new();
            if !added.is_empty() {
                parts.push(format!("+{}", preview_items(&added, 3)));
            }
            if !removed.is_empty() {
                parts.push(format!("−{}", preview_items(&removed, 3)));
            }
            if parts.is_empty() {
                "phrases".into()
            } else {
                format!("phrases {}", parts.join(" · "))
            }
        }
        "apply_match" => {
            let mut ids: Vec<String> = match args.get("match_controls") {
                Some(Value::Array(rows)) => rows.iter().filter_map(|r| r.get("id").and_then(Value::as_str).map(String::from)).collect(),
                Some(Value::Object(obj)) => obj.get("id").and_then(Value::as_str).map(|id| vec![id.to_string()]).unwrap_or_default(),
                _ => Vec::new(),
            };
            if ids.is_empty() {
                if let Some(id) = args.get("id").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    ids.push(id.to_string());
                }
            }
            if ids.is_empty() {
                "match ×0".into()
            } else {
                format!("match {}", preview_items(&ids, 4))
            }
        }
        "apply_house" => {
            let policy_label = |r: &Value| {
                r.get("label")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .or_else(|| r.get("id").and_then(Value::as_str))
                    .map(String::from)
            };
            let mut upsert: Vec<String> = match args.get("policies").or_else(|| args.get("policy")) {
                Some(Value::Array(rows)) => rows.iter().filter_map(policy_label).collect(),
                Some(row @ Value::Object(_)) => policy_label(row).into_iter().collect(),
                _ => Vec::new(),
            };
            if upsert.is_empty() && (args.get("effect").is_some() || args.get("id").is_some()) {
                if let Some(lbl) = policy_label(args) {
                    upsert.push(lbl);
                }
            }
            let removed = string_list(args, "remove");
            let mut parts = Vec::new();
            if !upsert.is_empty() {
                parts.push(format!("upsert {}", preview_items(&upsert, 3)));
            }
            if !removed.is_empty() {
                parts.push(format!("remove {}", preview_items(&removed, 3)));
            }
            if parts.is_empty() {
                "house".into()
            } else {
                format!("house · {}", parts.join(" · "))
            }
        }
        "apply_aliases" => {
            let id = args.get("entity_id").and_then(Value::as_str).unwrap_or("?");
            let aliases = string_list(args, "aliases");
            format!("{id} +[{}]", preview_items(&aliases, 4))
        }
        "apply_entity" => {
            let id = args.get("entity_id").and_then(Value::as_str).unwrap_or("?");
            let mut flags = Vec::new();
            if let Some(p) = args.get("preferred").and_then(Value::as_bool) {
                flags.push(format!("preferred={p}"));
            }
            if let Some(ig) = args.get("nlu_ignore").and_then(Value::as_bool) {
                flags.push(format!("nlu_ignore={ig}"));
            }
            if args.get("aliases").and_then(Value::as_array).is_some() {
                flags.push(format!("aliases=[{}]", preview_items(&string_list(args, "aliases"), 3)));
            }
            let rm = string_list(args, "remove_aliases");
            if !rm.is_empty() {
                flags.push(format!("−[{}]", preview_items(&rm, 3)));
            }
            if flags.is_empty() {
                format!("entity {id}")
            } else {
                format!("{id} ({})", flags.join(", "))
            }
        }
        "apply_area" => {
            let pairs: Vec<String> = if let Some(rows) = args.get("assignments").and_then(Value::as_array) {
                rows.iter()
                    .filter_map(|r| {
                        let e = r.get("entity_id")?.as_str()?;
                        let a = r.get("area").and_then(Value::as_str).unwrap_or("");
                        Some(format!("{e} → {}", if a.is_empty() { "∅" } else { a }))
                    })
                    .collect()
            } else {
                let e = args.get("entity_id").and_then(Value::as_str).unwrap_or("?");
                let a = args.get("area").and_then(Value::as_str).unwrap_or("");
                vec![format!("{e} → {}", if a.is_empty() { "∅" } else { a })]
            };
            preview_items(&pairs, 3)
        }
        "apply_speech" => format!("speech {}", args.get("rule_id").and_then(Value::as_str).unwrap_or("?")),
        "apply_engine" => trainer_settings::engine_summary(args),
        "apply_ui" => trainer_settings::ui_summary(args),
        "auto_configure_klar" => format!("auto-configure ({})", args.get("profile").and_then(Value::as_str).unwrap_or("balanced")),
        _ => name.to_string(),
    }
}

fn preview_items(items: &[String], max: usize) -> String {
    if items.len() <= max {
        items.join(", ")
    } else {
        format!("{}, +{}", items[..max].join(", "), items.len() - max)
    }
}

async fn preview_aliases(state: &AppState, args: &Value) -> Result<Value, String> {
    let entity_id = arg_str(args, "entity_id")?;
    let aliases = string_list(args, "aliases");
    if aliases.is_empty() {
        return Err("aliases required".into());
    }
    let home = state.home.snapshot().await;
    if !home.entities.iter().any(|entity| entity.entity_id == entity_id) {
        return Err("entity is not on the graph".into());
    }
    Ok(json!({"ok": true, "errors": [], "warnings": [], "dry_run": []}))
}

async fn get_lexicon(state: &AppState, args: &Value) -> Result<Value, String> {
    let overlay = load_overlay(&state.data_dir).language;
    if let Some(path) = args.get("path").and_then(Value::as_str).filter(|path| !path.is_empty()) {
        return Ok(with_view("lexicon", json!({ "path": path, "delta": overlay.sets.get(path) })));
    }
    Ok(with_view("lexicon", json!({ "sets": overlay.sets })))
}

async fn list_matchers(state: &AppState) -> Result<Value, String> {
    let overlay = state.match_controls.lock().await.clone();
    let rows: Vec<Value> = match_catalog()
        .into_iter()
        .map(|row| {
            let hit = overlay.iter().find(|item| item.id == row.id);
            json!({"id": row.id, "precedence": hit.and_then(|item| item.precedence).unwrap_or(row.precedence), "enabled": hit.map(|item| item.enabled).unwrap_or(true)})
        })
        .collect();
    Ok(with_view("matchers", json!({ "matchers": rows })))
}

async fn apply_lexicon(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_write(state, "apply_lexicon", args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let language = merged_lexicon(state, args).await?;
    persist_language_overlay(state, language, "trainer lexicon").await.map_err(|_| "persist lexicon")?;
    Ok(with_view("write", json!({ "ok": true })))
}

async fn lexicon_proposal(state: &AppState, args: &Value) -> Result<Value, String> {
    let language = match args.get("language").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        Some(lang) => lang.to_string(),
        None => state.settings.lock().await.languages.first().cloned().unwrap_or_else(|| "de".into()),
    };
    let overlay = merged_lexicon(state, args).await?;
    Ok(json!({"layer": "language", "language": language, "language_overlay": overlay}))
}

async fn merged_lexicon(state: &AppState, args: &Value) -> Result<LanguageOverlay, String> {
    let path = arg_str(args, "path")?;
    if !is_lexicon_path(path) {
        return Err(format!("unknown set path {path}"));
    }
    let mut overlay = load_overlay(&state.data_dir).language;
    let delta = overlay.sets.entry(path.to_string()).or_default();
    for word in string_list(args, "add") {
        if !delta.add.iter().any(|item| item == &word) {
            delta.add.push(word.clone());
        }
        delta.remove.retain(|item| item != &word);
    }
    for word in string_list(args, "remove") {
        if !delta.remove.iter().any(|item| item == &word) {
            delta.remove.push(word.clone());
        }
        delta.add.retain(|item| item != &word);
    }
    Ok(overlay)
}

async fn normalized_match_controls(state: &AppState, args: &Value) -> Result<Vec<MatchControl>, String> {
    let raw_rows: Vec<Value> = if let Some(arr) = args.get("match_controls").and_then(Value::as_array) {
        arr.clone()
    } else if let Some(obj) = args.get("match_controls").and_then(Value::as_object) {
        vec![Value::Object(obj.clone())]
    } else if args.get("id").and_then(Value::as_str).is_some() {
        vec![args.clone()]
    } else {
        return Err("match_controls required".into());
    };
    let current = state.match_controls.lock().await.clone();
    let mut out = Vec::with_capacity(raw_rows.len());
    for mut row in raw_rows {
        if let Some(obj) = row.as_object_mut() {
            if !obj.contains_key("enabled") {
                let id = obj.get("id").and_then(Value::as_str).unwrap_or("");
                let existing = current.iter().find(|c| c.id == id).map(|c| c.enabled).unwrap_or(true);
                obj.insert("enabled".into(), json!(existing));
            }
        }
        let parsed: MatchControl = serde_json::from_value(row).map_err(|_| "invalid match_controls")?;
        out.push(parsed);
    }
    sanitize_match_controls(out)
}

async fn apply_match(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_write(state, "apply_match", args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let incoming = normalized_match_controls(state, args).await?;
    let merged = {
        let mut current = state.match_controls.lock().await.clone();
        for row in incoming {
            if let Some(existing) = current.iter_mut().find(|item| item.id == row.id) {
                existing.enabled = row.enabled;
                if row.precedence.is_some() {
                    existing.precedence = row.precedence;
                }
            } else {
                current.push(row);
            }
        }
        current
    };
    trainer_house::persist_policy_bundle(state, None, Some(merged)).await?;
    Ok(with_view("write", json!({ "ok": true })))
}

async fn apply_aliases(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_write(state, "apply_aliases", args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let entity_id = arg_str(args, "entity_id")?;
    for alias in string_list(args, "aliases") {
        state.apply_teach(entity_id, &alias).await;
    }
    Ok(with_view("write", json!({ "ok": true, "entity_id": entity_id, "aliases": string_list(args, "aliases") })))
}

async fn apply_area(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_write(state, "apply_area", args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let assigned = resolve_area_rows(state, args).await?;
    let rows: Vec<(String, String)> = assigned
        .iter()
        .filter_map(|row| Some((row.get("entity_id")?.as_str()?.to_string(), row.get("area")?.as_str()?.to_string())))
        .collect();
    state.apply_areas(&rows).await;
    Ok(with_view("write", json!({ "ok": true, "assigned": assigned })))
}

async fn resolve_area_rows(state: &AppState, args: &Value) -> Result<Vec<Value>, String> {
    let home = state.home.snapshot().await;
    let mut out = Vec::new();
    for (entity_id, raw_area) in area_assignments(args)? {
        if !home.entities.iter().any(|entity| entity.entity_id == entity_id) {
            return Err(format!("entity is not on the graph: {entity_id}"));
        }
        let area = resolve_area(&home, &raw_area)?;
        out.push(json!({"entity_id": entity_id, "area": area}));
    }
    Ok(out)
}

fn area_assignments(args: &Value) -> Result<Vec<(String, String)>, String> {
    if let Some(rows) = args.get("assignments").and_then(Value::as_array) {
        if rows.is_empty() {
            return Err("assignments required".into());
        }
        if rows.len() > 40 {
            return Err("too many assignments".into());
        }
        return rows.iter().map(|row| Ok((arg_str(row, "entity_id")?.to_string(), arg_area(row)?))).collect();
    }
    Ok(vec![(arg_str(args, "entity_id")?.to_string(), arg_area(args)?)])
}

fn arg_area(args: &Value) -> Result<String, String> {
    args.get("area").and_then(Value::as_str).map(|item| item.trim().to_string()).ok_or_else(|| "area required".into())
}

fn resolve_area(home: &crate::types::HomeGraph, raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Ok(String::new());
    }
    let folded = crate::parse::normalize::compact(raw);
    let hits: Vec<&str> = home
        .areas
        .iter()
        .filter(|area| {
            crate::parse::normalize::compact(&area.area_id) == folded
                || crate::parse::normalize::compact(&area.name) == folded
                || area.aliases.iter().any(|alias| crate::parse::normalize::compact(alias) == folded)
        })
        .map(|area| area.area_id.as_str())
        .collect();
    match hits.as_slice() {
        [area_id] => Ok((*area_id).to_string()),
        [] => Err(format!("area is not on the graph: {raw}")),
        _ => Err(format!("area is ambiguous: {raw}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::io::state::AppState;
    use crate::types::Settings;

    fn state(tag: &str) -> (TestDir, AppState) {
        let scratch = TestDir::new(&format!("trainer-apply-{tag}"));
        let dir = scratch.path().to_path_buf();
        let state = AppState::new(
            LoadedHome {
                graph: default_home(),
                settings: Settings::pinned("de"),
                custom: Vec::new(),
                language: Default::default(),
                policies: Vec::new(),
                speech_bank: Default::default(),
                match_controls: Vec::new(),
            },
            dir,
            None,
        );
        (scratch, state)
    }

    #[tokio::test]
    async fn merge_aliases_and_reject_unknown_entity() {
        let (_scratch, state) = state("alias");
        let ok = apply_aliases(&state, &json!({"entity_id":"light.wohnzimmer","aliases":["decke"]})).await.unwrap();
        assert_eq!(ok["ok"], true);
        let home = state.home.snapshot().await;
        let entity = home.entities.iter().find(|item| item.entity_id == "light.wohnzimmer").unwrap();
        assert!(entity.aliases.iter().any(|alias| alias == "decke"));
        assert!(preview_write(&state, "apply_aliases", &json!({"entity_id":"light.missing","aliases":["x"]})).await.is_err());
    }

    #[tokio::test]
    async fn apply_area_sets_room_and_rejects_bad_ids() {
        let (_scratch, state) = state("area");
        let ok = apply_area(&state, &json!({"entity_id":"light.wohnzimmer","area":"Büro"})).await.unwrap();
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["assigned"][0]["area"], "arbeitszimmer");
        let home = state.home.snapshot().await;
        let entity = home.entities.iter().find(|item| item.entity_id == "light.wohnzimmer").unwrap();
        assert_eq!(entity.area.as_deref(), Some("arbeitszimmer"));
        let overlay = load_overlay(&state.data_dir);
        assert_eq!(overlay.areas.get("light.wohnzimmer").map(String::as_str), Some("arbeitszimmer"));
        let batch = apply_area(
            &state,
            &json!({"assignments":[
                {"entity_id":"light.wohnzimmer","area":"wohnzimmer"},
                {"entity_id":"light.kuche_kuche","area":""}
            ]}),
        )
        .await
        .unwrap();
        assert_eq!(batch["assigned"][1]["area"], "");
        assert!(preview_write(&state, "apply_area", &json!({"entity_id":"light.missing","area":"wohnzimmer"})).await.is_err());
        assert!(preview_write(&state, "apply_area", &json!({"entity_id":"light.wohnzimmer","area":"keller"})).await.is_err());
    }

    #[tokio::test]
    async fn lexicon_merge_keeps_existing_and_validates() {
        let (_scratch, state) = state("lex");
        let first = json!({"language":"de","path":"nouns.light_nouns","add":["kugelchen"]});
        apply_lexicon(&state, &first).await.unwrap();
        apply_lexicon(&state, &json!({"language":"de","path":"nouns.light_nouns","add":["lampe"]})).await.unwrap();
        let overlay = load_overlay(&state.data_dir).language;
        let add = &overlay.sets.get("nouns.light_nouns").unwrap().add;
        assert!(add.contains(&"kugelchen".into()));
        assert!(add.contains(&"lampe".into()));
        let bad = preview_write(&state, "apply_lexicon", &json!({"language":"de","path":"nouns.light_nouns","add":["an"]})).await.unwrap();
        assert_eq!(bad["ok"], false);
    }
}
