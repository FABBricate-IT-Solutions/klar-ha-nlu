use super::index_lookup::{content_candidates, fixture_alias_candidates};
use super::score::{fuzzy_index_entities, fuzzy_tokens, score_entity, HomeNames};
use super::spans::LinkedNames;
use super::{entity_name_is_mentioned, resolve_from_candidates, token_hit, Resolved};
use crate::home::expose::assist_visible;
use crate::home::policy::is_infra;
use crate::home::roles::matches_domain;
use crate::lang::catalog;
use crate::types::{EntityRec, HomeGraph};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

/// What one sentence was already read as. Routes and hypotheses ask the same questions about
/// the same words again; home and catalog do not change while a sentence is read.
#[derive(Default)]
struct Seen {
    reports: HashMap<(String, String), ResolveReport>,
    links: HashMap<(String, String), LinkedNames>,
    scenes: HashMap<String, Option<String>>,
    names: HashMap<(), Rc<HomeNames>>,
    areas: HashMap<String, Vec<String>>,
    floors: HashMap<String, Vec<String>>,
    mentions: HashMap<String, bool>,
    fuzzy: HashMap<String, Vec<String>>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Seen>> = const { RefCell::new(None) };
}

pub(crate) struct Guard {
    previous: Option<Seen>,
}

impl Guard {
    pub(crate) fn enter() -> Self {
        Self { previous: ACTIVE.with(|slot| slot.borrow_mut().replace(Seen::default())) }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        ACTIVE.with(|slot| *slot.borrow_mut() = previous);
    }
}

/// The remembered answer, or a fresh one that is remembered while a [`Guard`] is held.
fn remembered<K: Eq + Hash, V: Clone>(pick: fn(&mut Seen) -> &mut HashMap<K, V>, key: impl FnOnce() -> K, read: impl FnOnce() -> V) -> V {
    if ACTIVE.with(|slot| slot.borrow().is_none()) {
        return read();
    }
    let key = key();
    if let Some(hit) = ACTIVE.with(|slot| slot.borrow_mut().as_mut().and_then(|seen| pick(seen).get(&key).cloned())) {
        return hit;
    }
    // Not under the borrow: reading asks for other remembered answers.
    let fresh = read();
    ACTIVE.with(|slot| {
        if let Some(seen) = slot.borrow_mut().as_mut() {
            pick(seen).insert(key, fresh.clone());
        }
    });
    fresh
}

pub(super) fn remembered_links(tokens: &[String], floors: &[String], read: impl FnOnce() -> LinkedNames) -> LinkedNames {
    remembered(|seen| &mut seen.links, || (joined(tokens), joined(floors)), read)
}

pub(crate) fn remembered_scene(tokens: &[String], read: impl FnOnce() -> Option<String>) -> Option<String> {
    remembered(|seen| &mut seen.scenes, || joined(tokens), read)
}

pub(super) fn remembered_names(read: impl FnOnce() -> HomeNames) -> Rc<HomeNames> {
    remembered(|seen| &mut seen.names, || (), || Rc::new(read()))
}

pub(super) fn remembered_areas(tokens: &[String], read: impl FnOnce() -> Vec<String>) -> Vec<String> {
    remembered(|seen| &mut seen.areas, || joined(tokens), read)
}

pub(super) fn remembered_floors(tokens: &[String], read: impl FnOnce() -> Vec<String>) -> Vec<String> {
    remembered(|seen| &mut seen.floors, || joined(tokens), read)
}

pub(super) fn remembered_mentions(tokens: &[String], read: impl FnOnce() -> bool) -> bool {
    remembered(|seen| &mut seen.mentions, || joined(tokens), read)
}

fn remembered_fuzzy(tokens: &[String], read: impl FnOnce() -> Vec<String>) -> Vec<String> {
    remembered(|seen| &mut seen.fuzzy, || joined(tokens), read)
}

fn joined(words: &[String]) -> String {
    let mut text = String::new();
    for word in words {
        text.push('\u{1f}');
        text.push_str(word);
    }
    text
}

#[derive(Debug, Clone)]
pub(crate) struct ResolveEvidence {
    pub target: String,
    pub kind: &'static str,
    pub score: f64,
    pub exact: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ResolveReport {
    pub resolved: Resolved,
    pub ranked: Vec<ResolveEvidence>,
    pub margin: f64,
}

pub(crate) fn resolve_scored(tokens: &[String], home: &HomeGraph, domain: Option<&str>) -> ResolveReport {
    remembered(|seen| &mut seen.reports, || (joined(tokens), domain.unwrap_or("").to_string()), || score_and_resolve(tokens, home, domain))
}

fn score_and_resolve(tokens: &[String], home: &HomeGraph, domain: Option<&str>) -> ResolveReport {
    let fuzzy_owned = remembered_fuzzy(tokens, || fuzzy_tokens(tokens, home).into_iter().map(str::to_string).collect());
    let fuzzy: Vec<&str> = fuzzy_owned.iter().map(String::as_str).collect();
    let scored = collect_scored(tokens, home, domain, &fuzzy);
    let candidates = scored.iter().filter(|(_, entity)| !crate::parse::calendar::is_calendar_control(entity)).cloned().collect();
    let resolved = resolve_from_candidates(tokens, home, domain, candidates);
    rank(tokens, home, scored, resolved)
}

fn collect_scored(tokens: &[String], home: &HomeGraph, domain: Option<&str>, fuzzy: &[&str]) -> Vec<(f64, EntityRec)> {
    let eligible = |entity: &EntityRec| {
        assist_visible(entity, home)
            && !is_infra(entity)
            && !crate::home::policy::is_nlu_ignored(entity)
            && domain.is_none_or(|wanted| matches_domain(entity, wanted, &catalog()))
    };
    // R-09/R-08: score index hits (exact, capped fuzzy, catalog fixture aliases). Fall through to a
    // full walk only when nothing was seeded — never drop fixture aliases just because fuzzy missed.
    if let Some(index) = home.label_index.as_ref() {
        let mut hits: HashSet<usize> = content_candidates(tokens, index).into_iter().collect();
        if hits.is_empty() && !fuzzy.is_empty() {
            hits.extend(fuzzy_index_entities(fuzzy, index));
        }
        hits.extend(fixture_alias_candidates(tokens, home));
        if !hits.is_empty() {
            let scored: Vec<(f64, EntityRec)> = hits
                .into_iter()
                .filter_map(|entity_index| {
                    let entity = home.entities.get(entity_index)?;
                    if !eligible(entity) {
                        return None;
                    }
                    score_entity(tokens, fuzzy, entity, home).map(|score| (score, entity.clone()))
                })
                .collect();
            if !scored.is_empty() {
                return scored;
            }
        }
        // Indexed home: never O(entities×tokens). Named devices must seed via content/index
        // surfaces (including open-word aliases like TR "ac") — R-08/R-09.
        return Vec::new();
    }
    home.entities
        .iter()
        .filter(|entity| eligible(entity))
        .filter_map(|entity| score_entity(tokens, fuzzy, entity, home).map(|score| (score, entity.clone())))
        .collect()
}

fn rank(tokens: &[String], home: &HomeGraph, scored: Vec<(f64, EntityRec)>, resolved: Resolved) -> ResolveReport {
    let mut ranked: Vec<ResolveEvidence> = scored
        .into_iter()
        .map(|(score, entity)| ResolveEvidence { target: entity.entity_id, kind: "entity", score, exact: score >= 0.9 })
        .collect();
    for entity in &resolved.entities {
        if ranked.iter().any(|row| row.target == entity.entity_id) {
            continue;
        }
        let explicit = entity_name_is_mentioned(tokens, entity, home);
        ranked.push(ResolveEvidence {
            target: entity.entity_id.clone(),
            kind: "entity",
            score: if explicit { 0.92 } else { 0.82 },
            exact: explicit,
        });
    }
    for area in &resolved.areas {
        let exact = tokens.iter().any(|token| token == area)
            || home
                .areas
                .iter()
                .find(|record| record.area_id == *area)
                .is_some_and(|record| token_hit(tokens, &record.name) || record.aliases.iter().any(|alias| token_hit(tokens, alias)));
        ranked.push(ResolveEvidence { target: area.clone(), kind: "area", score: if exact { 1.0 } else { 0.88 }, exact });
    }
    ranked.sort_by(|left, right| {
        right
            .score
            .partial_cmp(&left.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.kind.cmp(right.kind))
            .then_with(|| left.target.cmp(&right.target))
    });
    ranked.dedup_by(|left, right| left.target == right.target && left.kind == right.kind);
    let margin = ranked.first().map(|best| best.score - ranked.get(1).map_or(0.0, |next| next.score)).unwrap_or(0.0);
    ResolveReport { resolved, ranked, margin }
}
