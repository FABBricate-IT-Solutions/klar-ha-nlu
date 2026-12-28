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
    let labels = folded_usable_labels(entity, home);
    let mut best = 0.0_f64;
    for label in labels {
        if label.is_empty() {
            continue;
        }
        if super::token_hit(tokens, &label)
            && !catalog().generic().contains(&label.as_str())
            && !catalog().is_conj(&label)
            && !catalog().is_filler(&label)
        {
            best = best.max(if label.contains(' ') || label.contains('_') { 1.0 } else { 0.94 });
            continue;
        }
        let parts: Vec<&str> = label.split([' ', '_']).filter(|p| !p.is_empty() && !catalog().generic().contains(p)).collect();
        if parts.len() > 1 && parts.iter().all(|p| tokens.iter().any(|t| token_eq(t, p))) {
            best = best.max(0.96);
            continue;
        }
        if let Some(hit) = fuzzy_label_window(tokens, fuzzy_tokens, &label) {
            best = best.max(target_confidence(hit));
        }
        for part in parts {
            if tokens.iter().any(|t| token_eq(t, part) && part.len() > 3) {
                best = best.max(0.9);
            }
            if best >= 0.86 {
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

fn fuzzy_label_window(tokens: &[String], fuzzy_tokens: &[&str], label: &str) -> Option<Evidence> {
    let candidate = compact(label);
    if candidate.len() < 6 {
        return None;
    }
    let max_width = tokens.len().min(3);
    (1..=max_width)
        .flat_map(|width| tokens.windows(width))
        .filter(|window| window.iter().filter(|token| fuzzy_tokens.contains(&token.as_str())).count() == 1)
        .filter_map(|window| evidence(&window.join(""), &candidate, Profile::Target))
        .max_by(|left, right| left.score.partial_cmp(&right.score).unwrap_or(std::cmp::Ordering::Equal))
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
    // Area/floor surfaces stay authoritative even when the inverted index is stale (aliases
    // added after the last rebuild). PT "quarto" is a protected typo of number "quatro"; without
    // this check the clause gate drops bedroom commands. Skip the full entity walk when indexed (R-09).
    if area_or_floor_token(token, home) {
        return true;
    }
    if let Some(index) = home.label_index.as_ref() {
        return index.tokens.contains(token);
    }
    home.entities.iter().any(|entity| {
        label_has_token(token, &entity.name)
            || entity.aliases.iter().any(|alias| label_has_token(token, alias))
            || entity.tags.iter().any(|tag| label_has_token(token, tag))
    })
}

fn area_or_floor_token(token: &str, home: &HomeGraph) -> bool {
    home.areas.iter().any(|area| {
        label_has_token(token, &area.area_id)
            || label_has_token(token, &area.name)
            || area.aliases.iter().any(|alias| label_has_token(token, alias))
    }) || home.floors.iter().any(|floor| {
        label_has_token(token, &floor.floor_id)
            || label_has_token(token, &floor.name)
            || floor.aliases.iter().any(|alias| label_has_token(token, alias))
    })
}

fn label_has_token(token: &str, label: &str) -> bool {
    fold_label(label).split([' ', '_']).filter(|part| !part.is_empty()).any(|part| token_eq(token, part))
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

fn folded_usable_labels(entity: &EntityRec, home: &HomeGraph) -> Vec<String> {
    let Some(index) = home.label_index.as_ref() else {
        return usable_labels(entity, home).into_iter().map(|label| fold_label(&label)).collect();
    };
    let Some(rows) = index.entities.get(&entity.entity_id) else {
        return usable_labels(entity, home).into_iter().map(|label| fold_label(&label)).collect();
    };
    let generic = is_generic_room_light(entity, home, &catalog());
    rows.iter()
        .filter(|row| !row.tag || !crate::home::roles::is_role_tag(&row.raw, &catalog()))
        .filter(|row| !generic || !stolen_label(&row.raw, entity, home))
        .map(|row| row.folded.clone())
        .collect()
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
    if folded.is_empty() {
        return true;
    }
    if catalog().named_device().iter().any(|n| compact(n) == folded) {
        return true;
    }
    let names = remembered_names(|| HomeNames::read(home));
    if names.areas.contains(&folded) {
        return true;
    }
    if names.entities.get(&folded).is_some_and(|ids| ids.iter().any(|id| *id != entity.entity_id)) {
        return true;
    }
    let parts: Vec<String> = label.split(|c: char| !c.is_ascii_alphanumeric()).map(compact).filter(|p| !p.is_empty()).collect();
    !parts.is_empty() && parts.iter().all(|p| catalog().generic().contains(&p.as_str())) && sibling_lights(home, entity) > 0
}

fn sibling_lights(home: &HomeGraph, entity: &EntityRec) -> usize {
    home.entities
        .iter()
        .filter(|other| {
            other.entity_id != entity.entity_id && other.domain == "light" && !is_infra_light(other) && other.area == entity.area
        })
        .count()
}
