use crate::home::classify::is_generic_room_light;
use crate::home::policy::is_infra_light;
use crate::lang::catalog;
use crate::parse::fuzzy::{evidence, Evidence, Profile};
use crate::parse::infer::names_fixture;
use crate::parse::normalize::{compact, fold_label, fold_umlaut};
use crate::types::{EntityRec, HomeGraph};

use super::report::remembered_names;
use super::token_eq;
use std::collections::{HashMap, HashSet};

pub(super) fn sort_hits(hits: &mut [(f64, EntityRec)], tokens: &[String], home: &HomeGraph) {
    hits.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| overlap(tokens, &b.1, home).cmp(&overlap(tokens, &a.1, home)))
            .then_with(|| longest_label_hit(tokens, &b.1, home).cmp(&longest_label_hit(tokens, &a.1, home)))
            .then_with(|| light_beats_script(&b.1, &a.1))
            .then_with(|| a.1.entity_id.cmp(&b.1.entity_id))
    });
}

fn longest_label_hit(tokens: &[String], entity: &EntityRec, home: &HomeGraph) -> usize {
    usable_labels(entity, home)
        .into_iter()
        .map(|label| {
            let folded = fold_label(&label);
            if super::token_hit(tokens, &folded) {
                compact(&folded).chars().count()
            } else {
                folded
                    .split([' ', '_'])
                    .filter(|part| !part.is_empty() && tokens.iter().any(|token| token_eq(token, part)))
                    .map(|part| part.chars().count())
                    .max()
                    .unwrap_or(0)
            }
        })
        .max()
        .unwrap_or(0)
}

fn light_beats_script(left: &EntityRec, right: &EntityRec) -> std::cmp::Ordering {
    fn rank(entity: &EntityRec) -> u8 {
        match entity.domain.as_str() {
            "light" => 2,
            "script" | "scene" => 0,
            _ => 1,
        }
    }
    rank(left).cmp(&rank(right))
}

pub(super) fn overlap(tokens: &[String], entity: &EntityRec, home: &HomeGraph) -> usize {
    usable_labels(entity, home)
        .into_iter()
        .map(|label| fold_label(&label).split([' ', '_']).filter(|p| !p.is_empty() && tokens.iter().any(|t| token_eq(t, p))).count())
        .max()
        .unwrap_or(0)
}

/// R-08: cap fuzzy work so 256 unknown Latin tokens stay under a fixed budget.
pub const MAX_FUZZY_TOKENS: usize = 8;

pub(super) fn fuzzy_tokens<'a>(tokens: &'a [String], home: &HomeGraph) -> Vec<&'a str> {
    if !tokens.iter().any(|token| catalog().verb(token).is_some()) {
        return Vec::new();
    }
    tokens
        .iter()
        .map(String::as_str)
        .filter(|token| token.chars().count() >= 5 && !known_target_token(token, home))
        .take(MAX_FUZZY_TOKENS)
        .collect()
}

pub(crate) fn has_fuzzy_target_token(tokens: &[String], home: &HomeGraph) -> bool {
    let unknowns: Vec<&str> = tokens
        .iter()
        .map(String::as_str)
        .filter(|token| token.chars().count() >= 5 && !known_target_token(token, home))
        .take(MAX_FUZZY_TOKENS)
        .collect();
    if unknowns.is_empty() {
        return false;
    }
    if let Some(index) = home.label_index.as_ref() {
        // Length- and prefix-gated probes against unique index tokens (R-08).
        return unknowns.iter().any(|token| fuzzy_index_token_hit(token, index));
    }
    unknowns.iter().any(|token| {
        home.areas.iter().any(|area| {
            fuzzy_label_token(token, &area.area_id)
                || fuzzy_label_token(token, &area.name)
                || area.aliases.iter().any(|alias| fuzzy_label_token(token, alias))
        }) || home.floors.iter().any(|floor| {
            fuzzy_label_token(token, &floor.floor_id)
                || fuzzy_label_token(token, &floor.name)
                || floor.aliases.iter().any(|alias| fuzzy_label_token(token, alias))
        }) || home.entities.iter().any(|entity| {
            fuzzy_label_token(token, &entity.name)
                || entity.aliases.iter().any(|alias| fuzzy_label_token(token, alias))
                || entity.tags.iter().any(|tag| fuzzy_label_token(token, tag))
        })
    })
}

/// Map capped fuzzy tokens onto entity indices via the label index (ASR typos).
pub(super) fn fuzzy_index_entities(fuzzy: &[&str], index: &crate::types::LabelIndex) -> Vec<usize> {
    let mut hits = std::collections::HashSet::new();
    for token in fuzzy.iter().take(MAX_FUZZY_TOKENS) {
        for known in index.tokens.iter().filter(|known| fuzzy_index_gate(token, known)) {
            if fuzzy_label_token(token, known) {
                if let Some(rows) = index.by_token.get(known.as_str()) {
                    hits.extend(rows.iter().copied());
                }
            }
        }
    }
    hits.into_iter().collect()
}

fn fuzzy_index_token_hit(token: &str, index: &crate::types::LabelIndex) -> bool {
    index.tokens.iter().any(|known| fuzzy_index_gate(token, known) && fuzzy_label_token(token, known))
}

fn fuzzy_index_gate(token: &str, known: &str) -> bool {
    let left = token.chars().count();
    let right = known.chars().count();
    left.abs_diff(right) <= 2 && token.chars().next() == known.chars().next()
}

pub(super) fn score_entity(tokens: &[String], fuzzy_tokens: &[&str], entity: &EntityRec, home: &HomeGraph) -> Option<f64> {
    let owned_labels;
    let indexed_rows = home.label_index.as_ref().and_then(|idx| idx.entities.get(&entity.entity_id));
    let generic = is_generic_room_light(entity, home, &catalog());
    let mut best = 0.0_f64;
    let mut check_label = |label: &str, comp: Option<&str>| {
        if label.is_empty() {
            return;
        }
        let cat = &catalog();
        if super::token_hit(tokens, label) && !cat.generic().contains(label) && !cat.is_conj(label) && !cat.is_filler(label) {
            best = best.max(if label.contains(' ') || label.contains('_') { 1.0 } else { 0.94 });
            return;
        }
        let parts: Vec<&str> = label.split([' ', '_']).filter(|p| !p.is_empty() && !cat.generic().contains(p)).collect();
        if parts.len() > 1 && parts.iter().all(|p| tokens.iter().any(|t| token_eq(t, p))) {
            best = best.max(0.96);
            return;
        }
        if !fuzzy_tokens.is_empty() {
            if let Some(hit) = fuzzy_label_window(tokens, fuzzy_tokens, label, comp) {
                best = best.max(target_confidence(hit));
            }
        }
        for part in parts {
            if tokens.iter().any(|t| token_eq(t, part) && part.len() > 3) {
                best = best.max(0.9);
            }
            if best >= 0.86 || fuzzy_tokens.is_empty() {
                continue;
            }
            for t in fuzzy_tokens {
                if part.len() <= 4 {
                    continue;
                }
                if let Some(hit) = evidence(t, part, Profile::Target) {
                    best = best.max(target_confidence(hit));
                }
            }
        }
    };
    if let Some(rows) = indexed_rows {
        let cat = &catalog();
        for row in rows {
            if row.tag && crate::home::roles::is_role_tag(&row.raw, cat) {
                continue;
            }
            if generic && stolen_label_compact(&row.raw, &row.compact, entity, home) {
                continue;
            }
            check_label(&row.folded, Some(&row.compact));
        }
    } else {
        owned_labels = usable_labels(entity, home);
        for raw in &owned_labels {
            let folded = fold_label(raw);
            check_label(&folded, None);
        }
    }
    if best < 0.86 {
        if let Some(short) = short_name_token(entity) {
            if tokens.iter().any(|t| t == &short) {
                best = 0.92;
            }
        }
        best = best.max(fixture_boost(tokens, entity));
    }
    best = best.max(outlet_boost(tokens, entity));
    (best >= 0.86).then_some(best)
}

pub(super) fn entity_name_evidence(tokens: &[String], entity: &EntityRec, home: &HomeGraph) -> bool {
    score_entity(tokens, &fuzzy_tokens(tokens, home), entity, home).is_some()
        || (entity.domain == "todo"
            && usable_labels(entity, home).iter().any(|label| {
                let label = compact(&fold_umlaut(label));
                !label.is_empty()
                    && tokens.iter().any(|token| {
                        let token = compact(token);
                        catalog().list_nouns().iter().any(|suffix| token == format!("{label}{}", compact(suffix)))
                    })
            }))
}

fn fuzzy_label_window(tokens: &[String], fuzzy_tokens: &[&str], label: &str, precomp: Option<&str>) -> Option<Evidence> {
    let owned;
    let candidate = match precomp {
        Some(c) => c,
        None => {
            owned = compact(label);
            &owned
        }
    };
    if candidate.len() < 6 {
        return None;
    }
    let max_width = tokens.len().min(3);
    let mut best: Option<Evidence> = None;
    let mut buf = String::new();
    for width in 1..=max_width {
        for window in tokens.windows(width) {
            if window.iter().filter(|token| fuzzy_tokens.contains(&token.as_str())).count() != 1 {
                continue;
            }
            let observed: &str = if width == 1 {
                &window[0]
            } else {
                buf.clear();
                for token in window {
                    buf.push_str(token);
                }
                &buf
            };
            if let Some(hit) = evidence(observed, candidate, Profile::Target) {
                if best.as_ref().is_none_or(|prev| hit.score > prev.score) {
                    best = Some(hit);
                }
            }
        }
    }
    best
}

pub(crate) fn known_target_token(token: &str, home: &HomeGraph) -> bool {
    let cat = &catalog();
    if cat.generic().contains(token)
        || cat.is_filler(token)
        || cat.is_particle(token)
        || cat.verb(token).is_some()
        || cat.domain_map.contains_key(token)
        || cat.number(token).is_some()
        || cat.color(token).is_some()
    {
        return true;
    }
    if let Some(index) = home.label_index.as_ref() {
        if index.tokens.contains(token) {
            return true;
        }
        // Area/floor surfaces stay authoritative even when the inverted index is stale (aliases
        // added after the last rebuild) or matched via synonym/inflection.
        return area_or_floor_token(token, home);
    }
    if area_or_floor_token(token, home) {
        return true;
    }
    home.entities.iter().any(|entity| {
        label_has_token(token, &entity.name)
            || entity.aliases.iter().any(|alias| label_has_token(token, alias))
            || entity.tags.iter().any(|tag| label_has_token(token, tag))
    })
}

fn area_or_floor_token(token: &str, home: &HomeGraph) -> bool {
    let area_hit = if let Some(index) = home.label_index.as_ref().filter(|idx| idx.areas_fresh(&home.areas)) {
        index.areas.iter().any(|area| area.folded_labels.iter().any(|label| folded_has_token(token, label)))
    } else {
        home.areas.iter().any(|area| {
            label_has_token(token, &area.area_id)
                || label_has_token(token, &area.name)
                || area.aliases.iter().any(|alias| label_has_token(token, alias))
        })
    };
    if area_hit {
        return true;
    }
    if let Some(index) = home.label_index.as_ref().filter(|idx| idx.floors_fresh(&home.floors)) {
        index.floors.iter().any(|floor| floor.folded_labels.iter().any(|label| folded_has_token(token, label)))
    } else {
        home.floors.iter().any(|floor| {
            label_has_token(token, &floor.floor_id)
                || label_has_token(token, &floor.name)
                || floor.aliases.iter().any(|alias| label_has_token(token, alias))
        })
    }
}

fn folded_has_token(token: &str, folded: &str) -> bool {
    folded.split([' ', '_']).filter(|part| !part.is_empty()).any(|part| token_eq(token, part))
}

fn label_has_token(token: &str, label: &str) -> bool {
    folded_has_token(token, &fold_label(label))
}

fn fuzzy_label_token(token: &str, label: &str) -> bool {
    let folded = fold_label(label);
    evidence(token, &compact(&folded), Profile::Target).is_some()
        || folded.split([' ', '_']).filter(|part| !part.is_empty()).any(|part| evidence(token, part, Profile::Target).is_some())
}

fn target_confidence(hit: Evidence) -> f64 {
    0.86 + hit.score * 0.03
}

fn fixture_boost(tokens: &[String], entity: &EntityRec) -> f64 {
    let name = compact(&entity.name);
    if tokens.iter().any(|t| {
        catalog().fixture_alias(t).iter().any(|alias| {
            let a = compact(alias);
            a.len() >= 5 && !catalog().generic().contains(&a.as_str()) && names_fixture(&name, &a)
        })
    }) {
        0.94
    } else {
        0.0
    }
}

fn outlet_boost(tokens: &[String], entity: &EntityRec) -> f64 {
    if !catalog().any(tokens, catalog().outlet_words()) {
        return 0.0;
    }
    let id = entity.entity_id.to_ascii_lowercase();
    let name = compact(&entity.name);
    if catalog().outlet_words().iter().any(|word| id.contains(word) || name.contains(word)) {
        0.97
    } else {
        0.0
    }
}

fn short_name_token(entity: &EntityRec) -> Option<String> {
    let cat = &catalog();
    entity.name.split(|c: char| !c.is_ascii_alphanumeric()).map(compact).find(|part| {
        part.len() >= 2
            && part.len() <= 3
            && !catalog().generic().contains(&part.as_str())
            && !cat.is_particle(part)
            && !cat.is_filler(part)
            && !matches!(part.as_str(), "von" | "vom" | "of" | "und" | "and")
            && !cat.on_words().contains(part.as_str())
            && !cat.off_words().contains(part.as_str())
    })
}

fn usable_labels(entity: &EntityRec, home: &HomeGraph) -> Vec<String> {
    let generic = is_generic_room_light(entity, home, &catalog());
    std::iter::once(entity.name.clone())
        .chain(entity.aliases.iter().cloned())
        .chain(entity.tags.iter().filter(|tag| !crate::home::roles::is_role_tag(tag, &catalog())).cloned())
        .filter(|label| !generic || !stolen_label(label, entity, home))
        .collect()
}

/// The squeezed names of the home, to see whether a label already belongs to something else.
#[derive(Debug, Default)]
pub(super) struct HomeNames {
    areas: HashSet<String>,
    entities: HashMap<String, Vec<String>>,
}

impl HomeNames {
    fn read(home: &HomeGraph) -> Self {
        let mut names = Self::default();
        for area in &home.areas {
            names.areas.insert(compact(&area.name));
            names.areas.insert(compact(&area.area_id));
        }
        for entity in &home.entities {
            names.entities.entry(compact(&entity.name)).or_default().push(entity.entity_id.clone());
        }
        names
    }
}

fn stolen_label(label: &str, entity: &EntityRec, home: &HomeGraph) -> bool {
    let folded = compact(label);
    stolen_label_compact(label, &folded, entity, home)
}

fn stolen_label_compact(label: &str, folded: &str, entity: &EntityRec, home: &HomeGraph) -> bool {
    if folded.is_empty() {
        return true;
    }
    let cat = &catalog();
    if cat.named_device().contains(folded)
        || cat
            .named_device()
            .iter()
            .any(|n| n.bytes().any(|b| !b.is_ascii_alphanumeric() || b.is_ascii_uppercase()) && compact(n) == folded)
    {
        return true;
    }
    if let Some(index) = home.label_index.as_ref().filter(|idx| idx.areas_fresh(&home.areas) && idx.entities_fresh(&home.entities)) {
        if index.area_home_names.contains(folded) {
            return true;
        }
        if index.entity_home_names.get(folded).is_some_and(|ids| ids.iter().any(|id| id != &entity.entity_id)) {
            return true;
        }
    } else {
        let names = remembered_names(|| HomeNames::read(home));
        if names.areas.contains(folded) {
            return true;
        }
        if names.entities.get(folded).is_some_and(|ids| ids.iter().any(|id| *id != entity.entity_id)) {
            return true;
        }
    }
    let mut any_part = false;
    let mut all_generic = true;
    for part in label.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()) {
        any_part = true;
        let comp = compact(part);
        if !cat.generic().contains(comp.as_str()) {
            all_generic = false;
            break;
        }
    }
    any_part && all_generic && sibling_lights(home, entity) > 0
}

fn sibling_lights(home: &HomeGraph, entity: &EntityRec) -> usize {
    home.entities
        .iter()
        .filter(|other| {
            other.entity_id != entity.entity_id && other.domain == "light" && !is_infra_light(other) && other.area == entity.area
        })
        .count()
}
