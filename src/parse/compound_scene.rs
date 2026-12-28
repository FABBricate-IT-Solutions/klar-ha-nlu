use crate::home::expose::assist_visible;
use crate::lang::catalog;
use crate::parse::fuzzy::{evidence, Profile};
use crate::parse::infer::mentions_fixture_noun;
use crate::parse::media::is_media_move_or_play;
use crate::parse::normalize::{compact, fold_umlaut, tokenize, AreaNames};
use crate::parse::resolve::remembered_scene;
use crate::types::HomeGraph;

pub(crate) fn named_scene_or_script(tokens: &[String], home: &HomeGraph) -> Option<String> {
    remembered_scene(tokens, || read_scene_or_script(tokens, home))
}

fn read_scene_or_script(tokens: &[String], home: &HomeGraph) -> Option<String> {
    let media = is_media_move_or_play(tokens) || catalog().any(tokens, catalog().media_nouns());
    if media && !explicit_named_script(tokens, home) {
        return None;
    }
    let mentioned = tokens.iter().any(|t| catalog().scene_nouns().contains(t.as_str()) || catalog().script_words().contains(t.as_str()));
    if !mentioned && (catalog().any(tokens, catalog().light_nouns()) || mentions_fixture_noun(tokens)) {
        return None;
    }
    let rooms = AreaNames::read(&home.areas);
    let mut hits: Vec<String> = home
        .entities
        .iter()
        .filter(|e| assist_visible(e, home))
        .filter(|e| matches!(e.domain.as_str(), "scene" | "script"))
        .filter(|e| {
            let tail = e.entity_id.rsplit('.').next().unwrap_or("");
            tokens.iter().any(|token| token == tail || scene_token(token) == tail)
                || scene_label_whole(tokens, tail)
                || scene_name_hit(tokens, &e.name, home, &rooms)
                || e.aliases.iter().any(|n| scene_label_whole(tokens, n) || scene_name_hit(tokens, n, home, &rooms))
        })
        .map(|e| e.entity_id.clone())
        .collect();
    if hits.len() > 1 {
        hits.retain(|id| scene_compact_hit(id, tokens, home, &rooms));
    }
    let named = mentioned || catalog().any(tokens, catalog().scene_named());
    let strong = hits.iter().any(|id| scene_compact_hit(id, tokens, home, &rooms));
    (hits.len() == 1 && (named || strong || tokens.iter().any(|t| t.len() > 5))).then_some(hits.pop()).flatten()
}

/// A media noun inside a script name ("Musique HA") is still that script.
/// A sentence that only says the media noun stays on the media path.
fn explicit_named_script(tokens: &[String], home: &HomeGraph) -> bool {
    home.entities
        .iter()
        .filter(|entity| assist_visible(entity, home))
        .filter(|entity| matches!(entity.domain.as_str(), "scene" | "script"))
        .any(|entity| {
            let tail = entity.entity_id.rsplit('.').next().unwrap_or("");
            explicit_label(tokens, tail)
                || explicit_label(tokens, &entity.name)
                || entity.aliases.iter().any(|alias| explicit_label(tokens, alias))
        })
}

fn explicit_label(tokens: &[String], label: &str) -> bool {
    scene_label_whole(tokens, label) && !media_only(label)
}

fn media_only(label: &str) -> bool {
    let parts: Vec<String> = label
        .split(|c: char| !crate::parse::normalize::is_word_char(c))
        .filter(|part| !part.is_empty())
        .map(compact)
        .filter(|part| !part.is_empty())
        .collect();
    !parts.is_empty() && parts.iter().all(|part| catalog().media_nouns().contains(part.as_str()))
}

fn scene_label_whole(tokens: &[String], label: &str) -> bool {
    let label = compact(label);
    let parts: Vec<String> = tokens.iter().map(|token| compact(token)).filter(|token| !token.is_empty()).collect();
    if parts.iter().any(|token| token == &label) {
        return label.len() > 3 || (label.len() >= 2 && !short_scene_alias_is_generic(&label));
    }
    label.len() > 3 && (2..=parts.len()).any(|width| parts.windows(width).any(|window| window.join("") == label))
}

fn short_scene_alias_is_generic(label: &str) -> bool {
    catalog().verb(label).is_some()
        || catalog().generic().contains(&label)
        || catalog().weak_scene().contains(label)
        || catalog().light_nouns().contains(label)
        || matches!(label, "all" | "alle" | "alles" | "aus" | "off" | "on" | "an")
}

fn scene_compact_hit(id: &str, tokens: &[String], home: &HomeGraph, rooms: &AreaNames) -> bool {
    let tail = id.rsplit('.').next().unwrap_or("");
    scene_label_whole(tokens, tail)
        || home.entities.iter().any(|entity| {
            entity.entity_id == id
                && (scene_name_hit(tokens, &entity.name, home, rooms)
                    || entity.aliases.iter().any(|alias| scene_label_whole(tokens, alias) || scene_name_hit(tokens, alias, home, rooms)))
        })
}

fn scene_token(token: &str) -> String {
    let mapped = catalog().scene_token(token);
    if mapped == token {
        fold_umlaut(token)
    } else {
        mapped
    }
}

/// A scene or a script starts on its whole name: every word of it, side by side. One
/// shared word ("open" in "Open Garage") is some other sentence.
fn scene_name_hit(tokens: &[String], name: &str, home: &HomeGraph, rooms: &AreaNames) -> bool {
    let cat = &catalog();
    // The name goes through the same word cleaning as the sentence, so both lose the same words.
    let parts: Vec<String> = rooms
        .strip_fillers(&tokenize(name))
        .iter()
        .map(|part| scene_token(part))
        .filter(|part| !cat.scene_nouns().contains(part.as_str()) && !cat.script_words().contains(part.as_str()))
        .collect();
    if !parts.iter().any(|p| p.len() > 3 && !cat.weak_scene().contains(p.as_str()) && scene_distinctive(p, home)) {
        return false;
    }
    let mapped: Vec<String> = tokens.iter().map(|t| scene_token(t)).collect();
    let allow_fuzzy = tokens.iter().any(|token| cat.verb(token).is_some());
    mapped.windows(parts.len()).any(|window| spoken_in(&parts, window, allow_fuzzy))
}

/// Every word of the name is one word of this stretch of the sentence, at most one of them misheard.
fn spoken_in(parts: &[String], window: &[String], allow_fuzzy: bool) -> bool {
    let mut free: Vec<&String> = window.iter().collect();
    let mut missed: Vec<&String> = Vec::new();
    for part in parts {
        match free.iter().position(|token| *token == part) {
            Some(at) => drop(free.swap_remove(at)),
            None => missed.push(part),
        }
    }
    match (missed.as_slice(), free.as_slice()) {
        ([], _) => true,
        ([part], [token]) => allow_fuzzy && token.len() >= 4 && evidence(token, part, Profile::Target).is_some(),
        _ => false,
    }
}

fn scene_distinctive(part: &str, home: &HomeGraph) -> bool {
    if catalog().light_nouns().contains(part) || catalog().generic().contains(&part) {
        return false;
    }
    let folded = compact(part);
    !folded.is_empty() && !home.areas.iter().any(|a| compact(&a.area_id) == folded || compact(&a.name) == folded)
}
