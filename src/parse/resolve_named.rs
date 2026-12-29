use crate::home::expose::assist_visible;
use crate::home::policy::is_infra;
use crate::lang::catalog;
use crate::parse::fuzzy::{select_unique, Evidence, Profile};
use crate::parse::infer::fixture_matches;
use crate::parse::normalize::{compact, fold_umlaut};
use crate::parse::resolve::{token_eq, token_hit};
use crate::types::{AreaRec, EntityRec, HomeGraph};

pub(crate) fn fuzzy_areas_for_home(tokens: &[String], home: &HomeGraph) -> Option<Vec<String>> {
    if !tokens.iter().any(|token| catalog().verb(token).is_some()) {
        return None;
    }
    if let Some(index) = home.label_index.as_ref().filter(|idx| idx.areas_fresh(&home.areas)) {
        return fuzzy_areas_from_labels(tokens, || {
            index.areas.iter().flat_map(|area| area.fuzzy_labels.iter().map(|label| (area.area_id.as_str(), label.as_str())))
        });
    }
    fuzzy_areas(tokens, &home.areas)
}

pub(crate) fn fuzzy_areas(tokens: &[String], areas: &[AreaRec]) -> Option<Vec<String>> {
    if !tokens.iter().any(|token| catalog().verb(token).is_some()) {
        return None;
    }
    let labels: Vec<(String, String)> = areas
        .iter()
        .flat_map(|area| {
            std::iter::once(compact(&area.name))
                .chain(std::iter::once(compact(&area.area_id)))
                .chain(area.aliases.iter().map(|alias| compact(alias)))
                .map(|label| (area.area_id.clone(), label))
        })
        .filter(|(_, label)| label.len() >= 6)
        .collect();
    fuzzy_areas_from_labels(tokens, || labels.iter().map(|(id, label)| (id.as_str(), label.as_str())))
}

fn fuzzy_areas_from_labels<'a, I>(tokens: &[String], labels: impl Fn() -> I) -> Option<Vec<String>>
where
    I: Iterator<Item = (&'a str, &'a str)>,
{
    let cat = &catalog();
    let mut hits: Vec<(String, Evidence)> = Vec::new();
    let mut buf = String::new();
    let max_width = tokens.len().min(3);
    for width in 1..=max_width {
        for window in tokens.windows(width) {
            if window.iter().all(|token| cat.generic().contains(&token.as_str())) {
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
            if observed.len() < 5 {
                continue;
            }
            let Some(hit) = select_unique(observed, labels(), Profile::Target) else {
                continue;
            };
            if let Some(existing) = hits.iter_mut().find(|(id, _)| id == hit.key) {
                if hit.evidence.score > existing.1.score {
                    existing.1 = hit.evidence;
                }
            } else {
                hits.push((hit.key.to_string(), hit.evidence));
            }
        }
    }
    hits.sort_by(|left, right| right.1.score.partial_cmp(&left.1.score).unwrap_or(std::cmp::Ordering::Equal));
    let winner = hits.first()?;
    (hits.len() == 1).then(|| vec![winner.0.clone()])
}

pub(crate) fn collect_named_devices(tokens: &[String], home: &HomeGraph) -> Option<Vec<EntityRec>> {
    let cat = &catalog();
    let mut found = Vec::new();
    for token in tokens {
        let generic_lamp = cat.light_nouns().contains(token.as_str()) || cat.light_singular().contains(token.as_str());
        let named = cat.named_device().contains(token.as_str()) && !generic_lamp;
        let ceiling = cat.ceiling().contains(token.as_str());
        let island = cat.island().contains(token.as_str());
        let bedside = cat.bedside().contains(token.as_str());
        let floor = token == "floor" || cat.fixture_alias("floor").contains(&token.as_str());
        let lamp = !floor && (token == "lamp" || cat.lamp_fixture().contains(token.as_str()));
        if !named && !ceiling && !island && !bedside && !lamp && !floor {
            continue;
        }
        for entity in &home.entities {
            if !assist_visible(entity, home) || entity.domain != "light" || is_infra(entity) || crate::home::policy::is_nlu_ignored(entity)
            {
                continue;
            }
            if found.iter().any(|have: &EntityRec| have.entity_id == entity.entity_id) {
                continue;
            }
            let alias_hit = entity.aliases.iter().any(|alias| {
                let folded = fold_umlaut(alias);
                !catalog().is_conj(&folded) && token_eq(token, &folded)
            });
            if token_hit(tokens, &fold_umlaut(&entity.name))
                || alias_hit
                || (ceiling && fixture_matches(entity, "ceiling"))
                || (island && fixture_matches(entity, "island"))
                || (bedside && fixture_matches(entity, token))
                || (floor && fixture_matches(entity, "floor"))
                || (lamp && fixture_matches(entity, "lamp"))
                || (named && fixture_matches(entity, token))
            {
                found.push(entity.clone());
            }
        }
    }
    (!found.is_empty()).then_some(found)
}
