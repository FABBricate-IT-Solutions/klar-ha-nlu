//! Lotse house-policy writes: upsert/remove, govern seeds, speech bank.

use super::args::{arg_str, string_list};
use super::reads::with_view;
use super::validate::validate_args;
use crate::io::state::AppState;
use crate::types::{
    govern_safety_seeds, sanitize_rules, sanitize_speech_bank, AreaRec, MatchControl, PolicyHit, PolicyRule, SpeechBank, SpeechBankEntry,
    SpeechVariant,
};
use serde_json::{json, Value};

pub async fn list_seeds(state: &AppState) -> Result<Value, String> {
    let house = state.policies.lock().await.clone();
    let seeds: Vec<Value> = govern_safety_seeds()
        .iter()
        .map(|seed| {
            let overlay = house.iter().find(|rule| rule.id == seed.id);
            json!({
                "id": seed.id,
                "label": overlay.map(|rule| rule.label.clone()).unwrap_or_else(|| seed.label.clone()),
                "effect": PolicyHit::from_effect(overlay.map(|rule| rule.effect).unwrap_or(seed.effect)).as_str(),
                "enabled": overlay.map(|rule| rule.enabled).unwrap_or(seed.enabled),
                "overlay": overlay.is_some(),
            })
        })
        .collect();
    Ok(with_view("seeds", json!({ "seeds": seeds })))
}

pub async fn list_speech(state: &AppState) -> Result<Value, String> {
    let bank = state.speech_bank.lock().await.clone();
    Ok(with_view("speech", json!({ "entries": bank.entries })))
}

pub async fn preview_house(state: &AppState, args: &Value) -> Result<Value, String> {
    let merged = merge_house(state, args).await?;
    let mut body = json!({"layer": "house", "policies": merged});
    if let Some(language) = args.get("language") {
        body["language"] = language.clone();
    }
    validate_args(state, &body).await
}

pub async fn apply_house(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_house(state, args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let merged = merge_house(state, args).await?;
    persist_policy_bundle(state, Some(merged.clone()), None).await?;
    Ok(with_view("write", json!({ "ok": true, "policies": merged.len(), "removed": string_list(args, "remove") })))
}

pub async fn preview_speech(state: &AppState, args: &Value) -> Result<Value, String> {
    let bank = merge_speech(state, args).await?;
    sanitize_speech_bank(bank.clone())?;
    Ok(json!({"ok": true, "errors": [], "warnings": [], "dry_run": [], "entries": bank.entries.len()}))
}

pub async fn apply_speech(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_speech(state, args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let bank = merge_speech(state, args).await?;
    let bank = sanitize_speech_bank(bank)?;
    *state.speech_bank.lock().await = bank.clone();
    persist_policy_bundle(state, None, None).await?;
    Ok(with_view(
        "write",
        json!({ "ok": true, "rule_id": arg_str(args, "rule_id")?, "variants": bank.entries.iter().find(|row| row.rule_id == arg_str(args, "rule_id").unwrap_or("")).map(|row| row.variants.len()).unwrap_or(0) }),
    ))
}

async fn merge_house(state: &AppState, args: &Value) -> Result<Vec<PolicyRule>, String> {
    let raw_rows = extract_policy_rows(args);
    let home = state.home.snapshot().await;
    let seeds = govern_safety_seeds();
    let mut normalized = Vec::with_capacity(raw_rows.len());
    for (idx, row) in raw_rows.into_iter().enumerate() {
        normalized.push(normalize_policy_row(row, idx, &home.areas, seeds)?);
    }
    let incoming = if normalized.is_empty() { Vec::new() } else { sanitize_rules(normalized)? };
    let remove = string_list(args, "remove");
    if incoming.is_empty() && remove.is_empty() {
        return Err("policies or remove required".into());
    }
    let mut current = state.policies.lock().await.clone();
    for rule in incoming {
        if let Some(existing) = current.iter_mut().find(|item| item.id == rule.id) {
            *existing = rule;
        } else {
            current.push(rule);
        }
    }
    current.retain(|rule| !remove.iter().any(|id| id == &rule.id));
    Ok(current)
}

fn extract_policy_rows(args: &Value) -> Vec<Value> {
    if let Some(arr) = args.get("policies").and_then(Value::as_array) {
        return arr.clone();
    }
    if let Some(obj) = args.get("policies").and_then(Value::as_object) {
        return vec![Value::Object(obj.clone())];
    }
    if let Some(obj) = args.get("policy").and_then(Value::as_object) {
        return vec![Value::Object(obj.clone())];
    }
    if args.get("effect").is_some() || args.get("id").is_some() {
        return vec![args.clone()];
    }
    Vec::new()
}

fn normalize_policy_row(mut row: Value, idx: usize, areas: &[AreaRec], seeds: &[PolicyRule]) -> Result<PolicyRule, String> {
    if let Some(obj) = row.as_object_mut() {
        if let Some(id) = obj.get("id").and_then(Value::as_str) {
            if let Some(seed) = seeds.iter().find(|s| s.id == id) {
                obj.entry("effect").or_insert_with(|| json!(PolicyHit::from_effect(seed.effect).as_str()));
                obj.entry("label").or_insert_with(|| json!(seed.label));
                if !obj.contains_key("when") {
                    if let Ok(when_val) = serde_json::to_value(&seed.when) {
                        obj.insert("when".into(), when_val);
                    }
                }
            }
        } else {
            let base = obj.get("label").and_then(Value::as_str).unwrap_or("house-rule");
            let mut slug = String::new();
            let mut prev_dash = false;
            for ch in base.to_lowercase().chars() {
                match ch {
                    'ä' => {
                        slug.push_str("ae");
                        prev_dash = false;
                    }
                    'ö' => {
                        slug.push_str("oe");
                        prev_dash = false;
                    }
                    'ü' => {
                        slug.push_str("ue");
                        prev_dash = false;
                    }
                    'ß' => {
                        slug.push_str("ss");
                        prev_dash = false;
                    }
                    c if c.is_ascii_alphanumeric() => {
                        slug.push(c);
                        prev_dash = false;
                    }
                    _ if !prev_dash && !slug.is_empty() => {
                        slug.push('-');
                        prev_dash = true;
                    }
                    _ => {}
                }
            }
            let slug: String = slug.trim_matches('-').chars().take(40).collect();
            let id = if slug.is_empty() { format!("rule-{}", idx + 1) } else { format!("rule-{slug}") };
            obj.insert("id".into(), json!(id));
        }
        if let Some(area_str) = obj.get("when").and_then(|w| w.get("area")).and_then(Value::as_str).map(str::to_string) {
            if !areas.iter().any(|a| a.area_id == area_str) {
                let needle = area_str.trim().to_lowercase();
                if let Some(found) = areas.iter().find(|a| {
                    a.area_id.to_lowercase() == needle
                        || a.name.to_lowercase() == needle
                        || a.aliases.iter().any(|al| al.to_lowercase() == needle)
                }) {
                    if let Some(when_obj) = obj.get_mut("when").and_then(Value::as_object_mut) {
                        when_obj.insert("area".into(), json!(found.area_id));
                    }
                }
            }
        }
    }
    serde_json::from_value(row).map_err(|_| "invalid policies".to_string())
}

async fn merge_speech(state: &AppState, args: &Value) -> Result<SpeechBank, String> {
    let rule_id = arg_str(args, "rule_id")?.to_string();
    let variants = parse_variants(args)?;
    let replace = args.get("replace").and_then(Value::as_bool).unwrap_or(true);
    let mut bank = state.speech_bank.lock().await.clone();
    match bank.entries.iter_mut().find(|row| row.rule_id == rule_id) {
        Some(entry) if replace => entry.variants = variants,
        Some(entry) => {
            for variant in variants {
                if let Some(existing) =
                    entry.variants.iter_mut().find(|row| row.language == variant.language && row.personality == variant.personality)
                {
                    *existing = variant;
                } else {
                    entry.variants.push(variant);
                }
            }
        }
        None => bank.entries.push(SpeechBankEntry { rule_id, variants }),
    }
    Ok(bank)
}

fn parse_variants(args: &Value) -> Result<Vec<SpeechVariant>, String> {
    let Some(rows) = args.get("variants").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    rows.iter()
        .map(|row| {
            Ok(SpeechVariant {
                language: row.get("language").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                personality: row.get("personality").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                text: row.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string(),
            })
        })
        .collect()
}

pub async fn persist_policy_bundle(
    state: &AppState,
    policies: Option<Vec<PolicyRule>>,
    match_controls: Option<Vec<MatchControl>>,
) -> Result<(), String> {
    let speech_bank = state.speech_bank.lock().await.clone();
    let policies_out = match policies {
        Some(rows) => rows,
        None => state.policies.lock().await.clone(),
    };
    let controls_out = match match_controls {
        Some(rows) => rows,
        None => state.match_controls.lock().await.clone(),
    };
    crate::io::change_history::save_policies(state, policies_out.clone(), speech_bank.clone(), controls_out.clone(), "trainer".into())
        .map_err(|_| "save overlay")?;
    *state.policies.lock().await = policies_out;
    *state.speech_bank.lock().await = speech_bank;
    *state.match_controls.lock().await = controls_out;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::types::{Settings, SEED_CONFIRM_LOCK};

    fn state(tag: &str) -> (TestDir, AppState) {
        let scratch = TestDir::new(&format!("trainer-house-{tag}"));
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
    async fn apply_house_removes_overlay_and_lists_seeds() {
        let (_scratch, state) = state("house");
        apply_house(
            &state,
            &json!({"policies":[{"id":"guest-block","enabled":true,"label":"Guest","when":{"entity_id":"light.wohnzimmer"},"effect":"block"}]}),
        )
        .await
        .unwrap();
        assert_eq!(state.policies.lock().await.len(), 1);
        apply_house(&state, &json!({"remove":["guest-block"]})).await.unwrap();
        assert!(state.policies.lock().await.is_empty());
        apply_house(
            &state,
            &json!({"policies":[{"id":SEED_CONFIRM_LOCK,"enabled":false,"label":"Lock off","when":{"domain":"lock"},"effect":"confirm"}]}),
        )
        .await
        .unwrap();
        let seeds = list_seeds(&state).await.unwrap();
        let lock = seeds["seeds"].as_array().unwrap().iter().find(|row| row["id"] == SEED_CONFIRM_LOCK).unwrap();
        assert_eq!(lock["enabled"], false);
        assert_eq!(lock["overlay"], true);
        apply_house(&state, &json!({"remove":[SEED_CONFIRM_LOCK]})).await.unwrap();
        let seeds = list_seeds(&state).await.unwrap();
        let lock = seeds["seeds"].as_array().unwrap().iter().find(|row| row["id"] == SEED_CONFIRM_LOCK).unwrap();
        assert_eq!(lock["enabled"], true);
        assert_eq!(lock["overlay"], false);
    }

    #[tokio::test]
    async fn apply_speech_writes_bank() {
        let (_scratch, state) = state("speech");
        apply_speech(&state, &json!({"rule_id":"guest-block","variants":[{"language":"de","personality":"default","text":"Gastmodus."}]}))
            .await
            .unwrap();
        let listed = list_speech(&state).await.unwrap();
        assert_eq!(listed["entries"][0]["rule_id"], "guest-block");
        assert_eq!(listed["entries"][0]["variants"][0]["text"], "Gastmodus.");
    }

    #[tokio::test]
    async fn apply_house_normalizes_single_policy_area_name_and_seed_toggle() {
        let (_scratch, state) = state("tolerant");
        // Top-level policy with human room name ("Wohnzimmer") instead of area_id and no explicit id
        apply_house(
            &state,
            &json!({"label": "Rollos Wohnzimmer bestätigen", "when": {"domain": "cover", "area": "Wohnzimmer"}, "effect": "confirm"}),
        )
        .await
        .unwrap();
        let rules = state.policies.lock().await.clone();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].id, "rule-rollos-wohnzimmer-bestaetigen");
        assert_eq!(rules[0].when.area.as_deref(), Some("wohnzimmer"));

        // Seed disable with just id + enabled:false (missing effect/label/when auto-filled from seed)
        apply_house(&state, &json!({"policies": [{"id": SEED_CONFIRM_LOCK, "enabled": false}]})).await.unwrap();
        let seeds = list_seeds(&state).await.unwrap();
        let lock = seeds["seeds"].as_array().unwrap().iter().find(|row| row["id"] == SEED_CONFIRM_LOCK).unwrap();
        assert_eq!(lock["enabled"], false);
    }
}
