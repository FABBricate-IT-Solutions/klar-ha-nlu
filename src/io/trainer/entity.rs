//! Lotse entity reads and writes: flags, alias replace, gaps with suggested rooms.

use super::args::{arg_bool, arg_str, string_list};
use super::reads::with_view;
use crate::home::assignment::suggested_area;
use crate::home::expose::assist_visible;
use crate::home::gaps::open_leftover;
use crate::home::overlay::{apply_overlay, load_overlay};
use crate::io::state::{save_failed, AppState};
use crate::lang::bound_catalog;
use crate::types::EntityRec;
use serde_json::{json, Value};

fn domain_synonym(token: &str) -> Option<&'static str> {
    match token {
        "licht" | "lichter" | "lampe" | "lampen" | "beleuchtung" | "leuchte" | "light" | "lights" => Some("light"),
        "heizung" | "heizungen" | "thermostat" | "klima" | "climate" => Some("climate"),
        "rollo" | "rollos" | "rollladen" | "jalousie" | "jalousien" | "vorhang" | "markise" | "cover" | "blinds" => Some("cover"),
        "fernseher" | "tv" | "glotze" | "musik" | "lautsprecher" | "medien" | "media" | "media_player" => Some("media_player"),
        "schalter" | "steckdose" | "steckdosen" | "switch" => Some("switch"),
        "schloss" | "schlösser" | "lock" => Some("lock"),
        "ventilator" | "lüfter" | "luefter" | "fan" => Some("fan"),
        "staubsauger" | "sauger" | "vacuum" => Some("vacuum"),
        "sensor" | "sensoren" | "temperatur" => Some("sensor"),
        _ => None,
    }
}

const COMPOUND_DOMAIN_SUFFIXES: &[(&str, &str)] = &[
    ("beleuchtung", "light"),
    ("thermostat", "climate"),
    ("rollladen", "cover"),
    ("lautsprecher", "media_player"),
    ("staubsauger", "vacuum"),
    ("steckdosen", "switch"),
    ("steckdose", "switch"),
    ("ventilator", "fan"),
    ("fernseher", "media_player"),
    ("heizungen", "climate"),
    ("jalousien", "cover"),
    ("jalousie", "cover"),
    ("schalter", "switch"),
    ("sensoren", "sensor"),
    ("heizung", "climate"),
    ("lichter", "light"),
    ("vorhang", "cover"),
    ("markise", "cover"),
    ("leuchte", "light"),
    ("schloss", "lock"),
    ("luefter", "fan"),
    ("lüfter", "fan"),
    ("sensor", "sensor"),
    ("lampen", "light"),
    ("lights", "light"),
    ("rollos", "cover"),
    ("licht", "light"),
    ("lampe", "light"),
    ("light", "light"),
    ("rollo", "cover"),
    ("klima", "climate"),
    ("musik", "media_player"),
    ("media", "media_player"),
    ("fan", "fan"),
    ("tv", "media_player"),
];

fn fold_compact(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.to_lowercase().chars() {
        match ch {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            c if c.is_alphanumeric() => out.push(c),
            _ => {}
        }
    }
    out
}

fn split_compound_token(tok: &str) -> Option<(&str, &'static str)> {
    for &(suffix, domain) in COMPOUND_DOMAIN_SUFFIXES {
        if let Some(stem) = tok.strip_suffix(suffix) {
            let trimmed = stem.trim_end_matches(['-', '_', 's', 'n']);
            if trimmed.chars().count() >= 2 {
                return Some((trimmed, domain));
            }
        }
    }
    None
}

fn is_wildcard_query(q: &str) -> bool {
    matches!(
        q,
        "*" | "alle"
            | "all"
            | "alles"
            | "alle geräte"
            | "alle geraete"
            | "alle entitäten"
            | "alle entitaeten"
            | "all devices"
            | "all entities"
            | "geräte"
            | "geraete"
            | "devices"
            | "entitäten"
            | "entitaeten"
            | "entities"
            | "tous"
            | "toutes"
            | "todos"
            | "todas"
            | "alle apparaten"
    )
}

pub async fn search_house(state: &AppState, args: &Value) -> Result<Value, String> {
    let mut raw_q = args.get("q").or_else(|| args.get("query")).and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
    let area_filter = args.get("area").and_then(Value::as_str).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let domain_filter = args
        .get("domain")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .map(|d| domain_synonym(&d).map(String::from).unwrap_or(d));
    let mut assist_only =
        arg_bool(args, "assist_only").or_else(|| arg_bool(args, "exposed_only")).or_else(|| arg_bool(args, "exposed")).unwrap_or(false);
    if is_wildcard_query(&raw_q) {
        raw_q.clear();
    }
    let home = state.home.snapshot().await;
    // Empty/wildcard search (e.g. "alle", "geräte", `{}`) defaults to Assist-visible devices
    // (or all devices when no Assist exposure list is configured) instead of failing.
    if raw_q.is_empty() && area_filter.is_none() && domain_filter.is_none() && !assist_only && home.assist.is_some() {
        assist_only = true;
    }
    let resolved_area_id: Option<String> = area_filter.as_ref().map(|needle| {
        let needle_compact = fold_compact(needle);
        home.areas
            .iter()
            .find(|a| {
                a.area_id.to_lowercase() == *needle
                    || a.name.to_lowercase() == *needle
                    || a.aliases.iter().any(|al| al.to_lowercase() == *needle)
                    || a.name.to_lowercase().contains(needle.as_str())
                    || (!needle_compact.is_empty() && fold_compact(&a.name) == needle_compact)
            })
            .map(|a| a.area_id.to_lowercase())
            .unwrap_or_else(|| needle.clone())
    });

    let raw_q_compact = fold_compact(&raw_q);
    let query_tokens: Vec<&str> = raw_q
        .split(|c: char| !c.is_alphanumeric() && c != '.' && c != '_')
        .filter(|t| !t.is_empty() && !matches!(*t, "im" | "in" | "der" | "die" | "das" | "den" | "dem" | "the"))
        .collect();

    let mut matched_entities: Vec<(&EntityRec, bool)> = home
        .entities
        .iter()
        .filter(|entity| {
            let exposed = assist_visible(entity, &home);
            if assist_only && !exposed {
                return false;
            }
            let area_rec = entity.area.as_deref().and_then(|aid| home.areas.iter().find(|a| a.area_id == aid));
            if let Some(want_area) = resolved_area_id.as_deref() {
                let entity_area_ok = entity.area.as_deref().is_some_and(|a| a.to_lowercase() == want_area)
                    || area_rec.is_some_and(|a| a.name.to_lowercase().contains(want_area));
                if !entity_area_ok {
                    return false;
                }
            }
            if let Some(want_dom) = domain_filter.as_deref() {
                if entity.domain.to_lowercase() != want_dom {
                    return false;
                }
            }
            if raw_q.is_empty() {
                return true;
            }
            let id_low = entity.entity_id.to_lowercase();
            let name_low = entity.name.to_lowercase();
            let dom_low = entity.domain.to_lowercase();
            let area_id_low = entity.area.as_deref().unwrap_or("").to_lowercase();
            let area_name_low = area_rec.map(|a| a.name.to_lowercase()).unwrap_or_default();
            let name_compact = fold_compact(&name_low);
            let id_compact = fold_compact(&id_low);
            let area_compact = fold_compact(&area_name_low);
            let area_plus_name_compact = format!("{area_compact}{name_compact}");

            if id_low.contains(&raw_q)
                || name_low.contains(&raw_q)
                || area_id_low.contains(&raw_q)
                || area_name_low.contains(&raw_q)
                || (!raw_q_compact.is_empty()
                    && (name_compact.contains(&raw_q_compact)
                        || id_compact.contains(&raw_q_compact)
                        || area_plus_name_compact.contains(&raw_q_compact)))
                || entity.aliases.iter().any(|alias| {
                    alias.to_lowercase().contains(&raw_q) || (!raw_q_compact.is_empty() && fold_compact(alias).contains(&raw_q_compact))
                })
                || area_rec.is_some_and(|a| a.aliases.iter().any(|al| al.to_lowercase().contains(&raw_q)))
            {
                return true;
            }
            if query_tokens.is_empty() {
                return false;
            }
            let matches_single_tok = |tok: &str| {
                let tok_compact = fold_compact(tok);
                let dom_match = domain_synonym(tok).is_some_and(|syn| dom_low == syn);
                dom_match
                    || dom_low == tok
                    || id_low.contains(tok)
                    || name_low.contains(tok)
                    || area_id_low.contains(tok)
                    || area_name_low.contains(tok)
                    || (!tok_compact.is_empty()
                        && (name_compact.contains(&tok_compact)
                            || id_compact.contains(&tok_compact)
                            || area_compact.contains(&tok_compact)))
                    || entity.aliases.iter().any(|alias| {
                        alias.to_lowercase().contains(tok) || (!tok_compact.is_empty() && fold_compact(alias).contains(&tok_compact))
                    })
                    || area_rec.is_some_and(|a| a.aliases.iter().any(|al| al.to_lowercase().contains(tok)))
            };
            query_tokens.iter().all(|tok| {
                if matches_single_tok(tok) {
                    return true;
                }
                if let Some((stem, dom)) = split_compound_token(tok) {
                    return dom_low == dom && matches_single_tok(stem);
                }
                false
            })
        })
        .map(|entity| (entity, assist_visible(entity, &home)))
        .collect();

    // Put Assist-visible (exposed) devices first so non-exposed sensors never crowd out lights/switches.
    matched_entities.sort_by(|(a, a_exp), (b, b_exp)| b_exp.cmp(a_exp).then_with(|| a.entity_id.cmp(&b.entity_id)));
    let total_entities = matched_entities.len();
    let exposed_count = matched_entities.iter().filter(|(_, exp)| *exp).count();
    let cap = if assist_only { 48 } else { 24 };
    let entities: Vec<Value> = matched_entities.into_iter().take(cap).map(|(entity, _)| entity_card(entity, &home)).collect();

    let area_query = area_filter.as_deref().unwrap_or(&raw_q);
    let areas: Vec<Value> = if area_query.is_empty() {
        Vec::new()
    } else {
        home.areas
            .iter()
            .filter(|area| {
                area.area_id.to_lowercase().contains(area_query)
                    || area.name.to_lowercase().contains(area_query)
                    || area.aliases.iter().any(|al| al.to_lowercase().contains(area_query))
            })
            .take(12)
            .map(|area| json!({"area_id": area.area_id, "name": area.name, "floor": area.floor_id}))
            .collect()
    };
    let floors: Vec<Value> = if raw_q.is_empty() {
        Vec::new()
    } else {
        home.floors
            .iter()
            .filter(|floor| {
                floor.floor_id.to_lowercase().contains(&raw_q)
                    || floor.name.to_lowercase().contains(&raw_q)
                    || floor.aliases.iter().any(|alias| alias.to_lowercase().contains(&raw_q))
            })
            .take(8)
            .map(|floor| json!({"floor_id": floor.floor_id, "name": floor.name, "aliases": floor.aliases}))
            .collect()
    };
    Ok(with_view(
        "house",
        json!({
            "entities": entities,
            "total_entities": total_entities,
            "exposed_count": exposed_count,
            "areas": areas,
            "floors": floors,
        }),
    ))
}

pub async fn get_entity(state: &AppState, args: &Value) -> Result<Value, String> {
    let entity_id = args
        .get("entity_id")
        .or_else(|| args.get("id"))
        .or_else(|| args.get("q"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "missing entity_id".to_string())?;
    let home = state.home.snapshot().await;
    home.entities
        .iter()
        .find(|entity| entity.entity_id == entity_id || entity.entity_id.eq_ignore_ascii_case(entity_id))
        .map(|entity| with_view("entity", entity_card(entity, &home)))
        .ok_or_else(|| "entity is not on the graph".into())
}

const DEFAULT_GAP_LIMIT: usize = 40;
const MAX_GAP_LIMIT: usize = 80;

pub async fn list_gaps(state: &AppState, args: &Value) -> Result<Value, String> {
    let settings = state.settings.lock().await.clone();
    let home = state.home.snapshot().await;
    let catalog = &bound_catalog(&settings);
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let limit = args.get("limit").and_then(Value::as_u64).map(|value| value as usize).unwrap_or(DEFAULT_GAP_LIMIT).clamp(1, MAX_GAP_LIMIT);
    let reason_filter = args.get("reason").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let domain_filter = args.get("domain").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let dismissed = load_overlay(&state.data_dir).ui.dismissed;
    let mut missing_area_count = 0usize;
    let mut weak_name_count = 0usize;
    let mut all = Vec::new();
    for entity in open_leftover(&home, catalog, &dismissed) {
        let reason = if entity.area.is_none() { "missing_area" } else { "weak_name" };
        if reason == "missing_area" {
            missing_area_count += 1;
        } else {
            weak_name_count += 1;
        }
        if let Some(want) = reason_filter {
            if !reason.eq_ignore_ascii_case(want) {
                continue;
            }
        }
        if let Some(dom) = domain_filter {
            if !entity.domain.eq_ignore_ascii_case(dom) {
                continue;
            }
        }
        let suggested = suggested_area(&entity, &home);
        all.push(json!({
            "entity_id": entity.entity_id,
            "name": entity.name,
            "domain": entity.domain,
            "area": entity.area,
            "reason": reason,
            "exposed": assist_visible(&entity, &home),
            "suggested_area": suggested.as_ref().map(|row| row.area_id.clone()),
            "suggested_name": suggested.as_ref().map(|row| row.name.clone()),
            "suggested_score": suggested.as_ref().map(|row| row.score),
        }));
    }
    let total = all.len();
    let gaps: Vec<Value> = all.into_iter().skip(offset).take(limit).collect();
    let next_offset = offset.saturating_add(gaps.len());
    Ok(with_view(
        "gaps",
        json!({
            "gaps": gaps,
            "offset": offset,
            "limit": limit,
            "total": total,
            "missing_area_count": missing_area_count,
            "weak_name_count": weak_name_count,
            "next_offset": if next_offset < total { Some(next_offset) } else { None::<usize> },
        }),
    ))
}

pub async fn preview_entity(state: &AppState, args: &Value) -> Result<Value, String> {
    let change = entity_change(args)?;
    let home = state.home.snapshot().await;
    if !home.entities.iter().any(|entity| entity.entity_id == change.entity_id) {
        return Err("entity is not on the graph".into());
    }
    Ok(json!({"ok": true, "errors": [], "warnings": [], "dry_run": [], "entity_id": change.entity_id}))
}

pub async fn apply_entity(state: &AppState, args: &Value) -> Result<Value, String> {
    let preview = preview_entity(state, args).await?;
    if preview.get("ok") != Some(&json!(true)) {
        return Err(preview.to_string());
    }
    let change = entity_change(args)?;
    persist_entity(state, &change).await?;
    Ok(with_view(
        "write",
        json!({
            "ok": true,
            "entity_id": change.entity_id,
            "aliases": change.aliases,
            "remove_aliases": change.remove_aliases,
            "preferred": change.preferred,
            "nlu_ignore": change.nlu_ignore,
        }),
    ))
}

fn entity_card(entity: &EntityRec, home: &crate::types::HomeGraph) -> Value {
    let suggested = suggested_area(entity, home);
    let live = home.entity_state(&entity.entity_id);
    let mut card = json!({
        "entity_id": entity.entity_id,
        "name": entity.name,
        "area": entity.area,
        "aliases": entity.aliases,
        "tags": entity.tags,
        "domain": entity.domain,
        "exposed": assist_visible(entity, home),
        "preferred": entity.tags.iter().any(|tag| tag == "preferred"),
        "nlu_ignore": entity.tags.iter().any(|tag| tag == "nlu_ignore"),
        "suggested_area": suggested.as_ref().map(|row| row.area_id.clone()),
        "suggested_name": suggested.as_ref().map(|row| row.name.clone()),
        "state_available": live.is_some(),
    });
    if let (Some(live), Some(obj)) = (live, card.as_object_mut()) {
        obj.insert("state".into(), json!(live.state));
        if !live.attributes.is_empty() {
            obj.insert("attributes".into(), json!(live.attributes));
        }
    }
    card
}

struct EntityChange {
    entity_id: String,
    aliases: Option<Vec<String>>,
    remove_aliases: Vec<String>,
    preferred: Option<bool>,
    nlu_ignore: Option<bool>,
}

fn entity_change(args: &Value) -> Result<EntityChange, String> {
    let entity_id = arg_str(args, "entity_id")?.to_string();
    let aliases = args
        .get("aliases")
        .and_then(Value::as_array)
        .map(|_| string_list(args, "aliases").into_iter().filter(|alias| valid_alias(alias)).collect::<Vec<_>>());
    let remove_aliases = string_list(args, "remove_aliases");
    let preferred = arg_bool(args, "preferred");
    let nlu_ignore = arg_bool(args, "nlu_ignore");
    if aliases.is_none() && remove_aliases.is_empty() && preferred.is_none() && nlu_ignore.is_none() {
        return Err("aliases, remove_aliases, preferred, or nlu_ignore required".into());
    }
    Ok(EntityChange { entity_id, aliases, remove_aliases, preferred, nlu_ignore })
}

fn valid_alias(alias: &str) -> bool {
    let chars = alias.chars().count();
    (2..=40).contains(&chars) && !alias.chars().any(char::is_control)
}

async fn persist_entity(state: &AppState, change: &EntityChange) -> Result<(), String> {
    let overlay = state
        .overlay
        .update(|overlay| {
            if let Some(aliases) = &change.aliases {
                overlay.aliases.insert(change.entity_id.clone(), aliases.clone());
            }
            if !change.remove_aliases.is_empty() {
                let list = overlay.aliases.entry(change.entity_id.clone()).or_default();
                list.retain(|alias| !change.remove_aliases.iter().any(|drop| drop == alias));
            }
            if let Some(preferred) = change.preferred {
                overlay.preferred.retain(|id| id != &change.entity_id);
                if preferred {
                    overlay.preferred.push(change.entity_id.clone());
                }
            }
            if let Some(ignore) = change.nlu_ignore {
                overlay.nlu_ignore.retain(|id| id != &change.entity_id);
                if ignore {
                    overlay.nlu_ignore.push(change.entity_id.clone());
                }
            }
            overlay.clone()
        })
        .map_err(save_failed)
        .map_err(|_| "save overlay")?;
    state
        .home
        .edit(|next| {
            apply_overlay(next, &overlay);
            let ent = next.entities.iter_mut().find(|entity| entity.entity_id == change.entity_id)?;
            if let Some(aliases) = &change.aliases {
                if !aliases.is_empty() {
                    ent.aliases = aliases.clone();
                }
            }
            for drop in &change.remove_aliases {
                ent.aliases.retain(|alias| alias != drop);
            }
            let mut tags = ent.tags.clone();
            tags.retain(|tag| tag != "preferred" && tag != "nlu_ignore");
            if overlay.preferred.iter().any(|id| id == &change.entity_id) {
                tags.push("preferred".into());
            }
            if overlay.nlu_ignore.iter().any(|id| id == &change.entity_id) {
                tags.push("nlu_ignore".into());
            }
            ent.tags = tags;
            Some(())
        })
        .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::test_dir::TestDir;
    use crate::home::{default_home, LoadedHome};
    use crate::types::Settings;

    fn state(tag: &str) -> (TestDir, AppState) {
        let scratch = TestDir::new(&format!("trainer-entity-{tag}"));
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
    async fn apply_entity_sets_flags_and_replaces_aliases() {
        let (_scratch, state) = state("flags");
        apply_entity(&state, &json!({"entity_id":"light.wohnzimmer","aliases":["kugel"],"preferred":true,"nlu_ignore":true}))
            .await
            .unwrap();
        let home = state.home.snapshot().await;
        let entity = home.entities.iter().find(|item| item.entity_id == "light.wohnzimmer").unwrap();
        assert_eq!(entity.aliases, vec!["kugel"]);
        assert!(entity.tags.iter().any(|tag| tag == "preferred"));
        assert!(entity.tags.iter().any(|tag| tag == "nlu_ignore"));
        apply_entity(&state, &json!({"entity_id":"light.wohnzimmer","remove_aliases":["kugel"],"preferred":false})).await.unwrap();
        let home = state.home.snapshot().await;
        let entity = home.entities.iter().find(|item| item.entity_id == "light.wohnzimmer").unwrap();
        assert!(!entity.aliases.iter().any(|alias| alias == "kugel"));
        assert!(!entity.tags.iter().any(|tag| tag == "preferred"));
        assert!(preview_entity(&state, &json!({"entity_id":"light.missing","preferred":true})).await.is_err());
    }

    #[tokio::test]
    async fn list_gaps_includes_suggested_area() {
        let (_scratch, state) = state("gaps");
        state.apply_areas(&[("light.wohnzimmer".into(), String::new())]).await;
        let out = list_gaps(&state, &json!({})).await.unwrap();
        let gaps = out["gaps"].as_array().unwrap();
        let row = gaps.iter().find(|item| item["entity_id"] == "light.wohnzimmer").unwrap();
        assert_eq!(row["reason"], "missing_area");
        assert_eq!(row["suggested_area"], "wohnzimmer");
        assert!(out["total"].as_u64().unwrap() >= 1);
    }

    #[tokio::test]
    async fn list_gaps_pages_a_six_hundred_gap_home_under_message_budget() {
        let (_scratch, state) = state("gaps-600");
        state
            .home
            .edit(|home| {
                for index in 0..600 {
                    home.entities.push(EntityRec {
                        entity_id: format!("light.gap_{index:04}"),
                        name: format!("Gap Fixture {index}"),
                        domain: "light".into(),
                        platform: None,
                        area: None,
                        aliases: Vec::new(),
                        tags: vec!["assist".into()],
                    });
                }
                Some(())
            })
            .await;
        let page = list_gaps(&state, &json!({"offset": 0, "limit": 40})).await.unwrap();
        let total = page["total"].as_u64().unwrap() as usize;
        assert!(total >= 600, "expected a 600-gap home, got {total}");
        assert_eq!(page["gaps"].as_array().unwrap().len(), 40);
        assert_eq!(page["next_offset"], 40);
        let body = page.to_string();
        assert!(body.chars().count() < crate::llm::MAX_MESSAGE_CHARS, "page must fit a tool message");
        let last_offset = total.saturating_sub(40);
        let last = list_gaps(&state, &json!({"offset": last_offset, "limit": 40})).await.unwrap();
        assert_eq!(last["gaps"].as_array().unwrap().len(), total - last_offset);
        assert!(last["next_offset"].is_null());
        let clipped = crate::io::trainer::chat::clip_tool_result("g".repeat(crate::llm::MAX_MESSAGE_CHARS + 1));
        assert!(clipped.chars().count() <= crate::llm::MAX_MESSAGE_CHARS / 2);
        // Unpaged dump of 600+ gaps would blow the message budget (R-14).
        let dump = list_gaps(&state, &json!({"offset": 0, "limit": 80})).await.unwrap();
        assert!(dump.to_string().chars().count() < crate::llm::MAX_MESSAGE_CHARS);
    }

    #[tokio::test]
    async fn search_house_matches_area_domain_tokens_and_prioritizes_exposed() {
        let (_scratch, state) = state("search-area");
        state
            .home
            .edit(|home| {
                // Add 30 non-exposed sensors in wohnzimmer before checking that exposed lights still appear first.
                for idx in 0..30 {
                    home.entities.push(EntityRec {
                        entity_id: format!("sensor.aa_wohnzimmer_diag_{idx:02}"),
                        name: format!("Wohnzimmer Diag {idx}"),
                        domain: "sensor".into(),
                        platform: None,
                        area: Some("wohnzimmer".into()),
                        aliases: Vec::new(),
                        tags: vec!["not_exposed".into()],
                    });
                }
                home.entities.push(EntityRec {
                    entity_id: "light.deckenlampe_x".into(),
                    name: "Deckenlampe".into(),
                    domain: "light".into(),
                    platform: None,
                    area: Some("wohnzimmer".into()),
                    aliases: Vec::new(),
                    tags: vec!["assist".into()],
                });
                Some(())
            })
            .await;

        let by_room_and_domain = search_house(&state, &json!({"q": "Wohnzimmer Licht"})).await.unwrap();
        let ids: Vec<&str> = by_room_and_domain["entities"].as_array().unwrap().iter().filter_map(|e| e["entity_id"].as_str()).collect();
        assert!(ids.contains(&"light.deckenlampe_x"), "expected room+domain token search to find light.deckenlampe_x, got {ids:?}");

        let by_area_only = search_house(&state, &json!({"area": "Wohnzimmer"})).await.unwrap();
        let first_exposed = by_area_only["entities"].as_array().unwrap()[0]["exposed"].as_bool().unwrap();
        assert!(first_exposed, "exposed entities must sort before non-exposed diagnostics");

        // Report #3: German compound queries like "wohnzimmerlicht" find lights in Wohnzimmer.
        let by_compound = search_house(&state, &json!({"q": "wohnzimmerlicht"})).await.unwrap();
        let compound_ids: Vec<&str> = by_compound["entities"].as_array().unwrap().iter().filter_map(|e| e["entity_id"].as_str()).collect();
        assert!(compound_ids.contains(&"light.deckenlampe_x"), "expected compound wohnzimmerlicht to match, got {compound_ids:?}");

        // Report #6: assist_only returns only exposed entities.
        let assist_only = search_house(&state, &json!({"assist_only": true})).await.unwrap();
        assert!(assist_only["entities"].as_array().unwrap().iter().all(|e| e["exposed"] == true));

        // Follow-up: empty `{}` or wildcard ("alle", "all", "tous") returns exposed devices instead of erroring.
        for payload in [json!({}), json!({"q": "alle"}), json!({"q": "all"}), json!({"q": "tous"})] {
            let res = search_house(&state, &payload).await.unwrap();
            assert!(!res["entities"].as_array().unwrap().is_empty(), "expected non-empty result for {payload}");
        }
    }
}
