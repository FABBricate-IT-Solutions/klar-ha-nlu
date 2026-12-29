use crate::home::expose::assist_visible;
use crate::lang::catalog;
use crate::parse::fuzzy::{evidence, Profile};
use crate::parse::infer::mentions_fixture_noun;
use crate::parse::media::is_media_move_or_play;
use crate::parse::normalize::{compact, compact_cow, fold_umlaut, strip_fillers_for_home, tokenize};
use crate::parse::resolve::remembered_scene;
use crate::types::{EntityRec, HomeGraph};

pub(crate) fn named_scene_or_script(tokens: &[String], home: &HomeGraph) -> Option<String> {
    remembered_scene(tokens, || read_scene_or_script(tokens, home))
}

fn read_scene_or_script(tokens: &[String], home: &HomeGraph) -> Option<String> {
    let candidates: Vec<&EntityRec> =
        home.entities.iter().filter(|e| matches!(e.domain.as_str(), "scene" | "script") && assist_visible(e, home)).collect();
    if candidates.is_empty() {
        return None;
    }
    let cat = &catalog();
    let compact_tokens: Vec<String> = tokens.iter().map(|token| compact(token)).filter(|token| !token.is_empty()).collect();
    let media = is_media_move_or_play(tokens) || cat.any(tokens, cat.media_nouns());
    if media && !explicit_named_script(&compact_tokens, &candidates) {
        return None;
    }
    let mentioned = tokens.iter().any(|t| cat.scene_nouns().contains(t.as_str()) || cat.script_words().contains(t.as_str()));
    if !mentioned && (cat.any(tokens, cat.light_nouns()) || mentions_fixture_noun(tokens)) {
        return None;
    }
    let mapped: Vec<String> = tokens.iter().map(|t| scene_token(t)).collect();
    let allow_fuzzy = tokens.iter().any(|token| cat.verb(token).is_some());
    let mut hits: Vec<&EntityRec> = candidates
        .into_iter()
        .filter(|e| {
            let tail = e.entity_id.rsplit('.').next().unwrap_or("");
            tokens.iter().zip(&mapped).any(|(token, m)| token == tail || m == tail)
                || scene_label_whole(&compact_tokens, tail)
                || scene_name_hit(&mapped, allow_fuzzy, &e.name, home)
                || e.aliases.iter().any(|n| scene_label_whole(&compact_tokens, n) || scene_name_hit(&mapped, allow_fuzzy, n, home))
        })
        .collect();
    if hits.len() > 1 {
        hits.retain(|e| scene_compact_hit(e, &compact_tokens, &mapped, allow_fuzzy, home));
    }
    let named = mentioned || cat.any(tokens, cat.scene_named());
    let strong = hits.iter().any(|e| scene_compact_hit(e, &compact_tokens, &mapped, allow_fuzzy, home));
    (hits.len() == 1 && (named || strong || tokens.iter().any(|t| t.len() > 5))).then(|| hits[0].entity_id.clone())
}

/// A media noun inside a script name ("Musique HA") is still that script.
/// A sentence that only says the media noun stays on the media path.
fn explicit_named_script(compact_tokens: &[String], candidates: &[&EntityRec]) -> bool {
    candidates.iter().any(|entity| {
        let tail = entity.entity_id.rsplit('.').next().unwrap_or("");
        explicit_label(compact_tokens, tail)
            || explicit_label(compact_tokens, &entity.name)
            || entity.aliases.iter().any(|alias| explicit_label(compact_tokens, alias))
    })
}

fn explicit_label(compact_tokens: &[String], label: &str) -> bool {
    scene_label_whole(compact_tokens, label) && !media_only(label)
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

fn scene_label_whole(parts: &[String], label: &str) -> bool {
    let label = compact_cow(label);
    if parts.iter().any(|token| token.as_str() == label.as_ref()) {
        return label.len() > 3 || (label.len() >= 2 && !short_scene_alias_is_generic(&label));
    }
    if label.len() <= 3 || parts.len() < 2 {
        return false;
    }
    let mut buf = String::new();
    (2..=parts.len()).any(|width| {
        parts.windows(width).any(|window| {
            let total_len: usize = window.iter().map(String::len).sum();
            if total_len != label.len() {
                return false;
            }
            buf.clear();
            for token in window {
                buf.push_str(token);
            }
            buf.as_str() == label.as_ref()
        })
    })
}

fn short_scene_alias_is_generic(label: &str) -> bool {
    catalog().verb(label).is_some()
        || catalog().generic().contains(&label)
        || catalog().weak_scene().contains(label)
        || catalog().light_nouns().contains(label)
        || matches!(label, "all" | "alle" | "alles" | "aus" | "off" | "on" | "an")
}

fn scene_compact_hit(entity: &EntityRec, compact_tokens: &[String], mapped: &[String], allow_fuzzy: bool, home: &HomeGraph) -> bool {
    let tail = entity.entity_id.rsplit('.').next().unwrap_or("");
    scene_label_whole(compact_tokens, tail)
        || scene_name_hit(mapped, allow_fuzzy, &entity.name, home)
        || entity.aliases.iter().any(|alias| scene_label_whole(compact_tokens, alias) || scene_name_hit(mapped, allow_fuzzy, alias, home))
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
fn scene_name_hit(mapped: &[String], allow_fuzzy: bool, name: &str, home: &HomeGraph) -> bool {
    let cat = &catalog();
    // The name goes through the same word cleaning as the sentence, so both lose the same words.
    let parts: Vec<String> = strip_fillers_for_home(&tokenize(name), home)
        .iter()
        .map(|part| scene_token(part))
        .filter(|part| !cat.scene_nouns().contains(part.as_str()) && !cat.script_words().contains(part.as_str()))
        .collect();
    if parts.is_empty() || mapped.len() < parts.len() {
        return false;
    }
    if !parts.iter().any(|p| p.len() > 3 && !cat.weak_scene().contains(p.as_str()) && scene_distinctive(p, home)) {
        return false;
    }
    // `spoken_in` requires every part except at most 1 (when `allow_fuzzy`) to match a token in `mapped`.
    let max_missing = usize::from(allow_fuzzy);
    let mut missing = 0usize;
    for part in &parts {
        if !mapped.iter().any(|token| token == part) {
            missing += 1;
            if missing > max_missing {
                return false;
            }
        }
    }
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
    let folded = compact_cow(part);
    if folded.is_empty() {
        return false;
    }
    if let Some(index) = home.label_index.as_ref().filter(|idx| idx.areas_fresh(&home.areas)) {
        return !index.area_home_names.contains(folded.as_ref());
    }
    !home.areas.iter().any(|a| compact(&a.area_id) == folded.as_ref() || compact(&a.name) == folded.as_ref())
}
