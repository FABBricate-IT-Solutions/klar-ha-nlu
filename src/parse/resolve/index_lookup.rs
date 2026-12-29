//! Inverted-index helpers for resolve (R-09).

use crate::home::labels::collapse_umlaut_digraphs;
use crate::lang::catalog;
use crate::lang::Catalog;
use crate::parse::infer::names_fixture;
use crate::parse::normalize::compact;
use crate::types::{EntityRec, HomeGraph, LabelIndex};
use std::collections::HashSet;

/// Entity indices whose non-tag label (primary name or alias) could match a span in `tokens`.
/// Covers exact tokens, compact forms, umlaut-digraph variants, synonyms, digit↔word pairs,
/// and inflected room stems so indexed homes never need an O(entities) fallback on misses.
pub(super) fn span_index_candidates(tokens: &[String], index: &LabelIndex) -> Vec<usize> {
    let cat = &catalog();
    let mut hits = HashSet::new();
    let mut add = |key: &str| {
        if let Some(rows) = index.span_by_token.get(key) {
            hits.extend(rows.iter().copied());
        }
    };
    for token in tokens {
        add(token);
        if let Some(collapsed) = collapse_umlaut_digraphs(token) {
            add(&collapsed);
        }
        let comp = compact(token);
        if comp != *token {
            add(&comp);
            if let Some(collapsed) = collapse_umlaut_digraphs(&comp) {
                add(&collapsed);
            }
        }
        for alias in cat.synonyms(token) {
            add(alias);
        }
        if let Some(value) = cat.number(token) {
            let digits = value.to_string();
            add(&digits);
        } else if let Ok(value) = token.parse::<i32>() {
            if let Some(word) = cat.number_word(value) {
                add(word);
            }
        }
        if token.len() >= 7 {
            for suffix in cat.morphology.effective_room_suffixes() {
                if let Some(stem) = token.strip_suffix(suffix) {
                    if stem.len() >= 6 {
                        add(stem);
                    }
                }
            }
        }
    }
    hits.into_iter().collect()
}

/// Prefer intersection when every content token hit the index; otherwise union.
/// Digits count so "fixture 1" does not score every `fixture*` row (R-09).
/// Multi-device lines fall back to union when AND would be empty.
pub(super) fn content_candidates(tokens: &[String], index: &LabelIndex) -> Vec<usize> {
    let cat = &catalog();
    // Tokens that already label an entity stay seeds even when they also act as open/verb
    // words (TR loanword "ac" on Klimaanlage) so indexed resolve never needs a full walk.
    let content: Vec<&str> =
        tokens.iter().map(String::as_str).filter(|token| is_content_token(token, cat) || index_surface_token(token, index)).collect();
    if content.is_empty() {
        return Vec::new();
    }
    let mut posting: Option<HashSet<usize>> = None;
    let mut all_hit = true;
    for token in &content {
        let Some(rows) = index.by_token.get(*token) else {
            all_hit = false;
            continue;
        };
        let set: HashSet<usize> = rows.iter().copied().collect();
        posting = Some(match posting {
            None => set,
            Some(prev) => prev.intersection(&set).copied().collect(),
        });
    }
    if all_hit {
        if let Some(set) = posting.filter(|set| !set.is_empty()) {
            return set.into_iter().collect();
        }
    }
    let mut union = HashSet::new();
    for token in &content {
        if let Some(rows) = index.by_token.get(*token) {
            union.extend(rows.iter().copied());
        }
    }
    union.into_iter().collect()
}

/// Catalog fixture words ("skottelgoed" → dishwasher) are not stored on entity labels.
/// Seed those rows so the indexed resolve path still scores them (parity packs).
pub(super) fn fixture_alias_candidates(tokens: &[String], home: &HomeGraph) -> Vec<usize> {
    let cat = &catalog();
    let needles: Vec<String> = tokens
        .iter()
        .flat_map(|token| cat.fixture_alias(token).iter().copied())
        .map(compact)
        .filter(|alias| alias.len() >= 5 && !cat.generic().contains(&alias.as_str()))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    if needles.is_empty() {
        return Vec::new();
    }
    home.entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| {
            let name = compact(&entity.name);
            needles.iter().any(|alias| names_fixture(&name, alias)).then_some(index)
        })
        .collect()
}

pub(super) fn entities_for_indices<'a>(home: &'a HomeGraph, indices: &[usize]) -> Vec<&'a EntityRec> {
    indices.iter().filter_map(|&index| home.entities.get(index)).collect()
}

fn is_content_token(token: &str, cat: &Catalog) -> bool {
    if cat.is_filler(token)
        || cat.is_particle(token)
        || cat.verb(token).is_some()
        || cat.on_words().contains(token)
        || cat.off_words().contains(token)
        || cat.open_words().contains(token)
        || cat.close_words().contains(token)
        || cat.all_words().contains(token)
        || cat.conjunctions().contains(token)
    {
        return false;
    }
    token.chars().count() >= 2 || token.chars().all(|ch| ch.is_ascii_digit())
}

fn index_surface_token(token: &str, index: &LabelIndex) -> bool {
    (token.chars().count() >= 2 || token.chars().all(|ch| ch.is_ascii_digit())) && index.by_token.contains_key(token)
}
