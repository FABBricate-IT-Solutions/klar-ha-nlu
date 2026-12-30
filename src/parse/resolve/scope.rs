use super::report::remembered_mentions;
use crate::home::expose::assist_visible;
use crate::home::roles::is_light_like;
use crate::lang::catalog;
use crate::parse::normalize::{compact, fold_umlaut};
use crate::parse::resolve::token_hit;
use crate::types::HomeGraph;

pub(crate) fn query_grounded(tokens: &[String], home: &HomeGraph, has_target: bool) -> bool {
    has_target || mentions_home(tokens, home)
}

pub(crate) fn mentions_home(tokens: &[String], home: &HomeGraph) -> bool {
    remembered_mentions(tokens, || compute_mentions_home(tokens, home))
}

fn compute_mentions_home(tokens: &[String], home: &HomeGraph) -> bool {
    let cat = &catalog();
    if cat.any(tokens, cat.temp_query())
        || cat.any(tokens, cat.light_nouns())
        || cat.any(tokens, cat.climate_nouns())
        || cat.any(tokens, cat.cover_nouns())
        || cat.any(tokens, cat.fan_nouns())
        || cat.any(tokens, cat.lock_nouns())
        || cat.any(tokens, cat.vacuum_nouns())
        || cat.any(tokens, cat.media_nouns())
        || cat.any(tokens, cat.timer_nouns())
        || cat.any(tokens, cat.list_nouns())
        || crate::parse::calendar::mentions_calendar(tokens)
        || cat.any(tokens, cat.scene_nouns())
        || cat.any(tokens, cat.named_device())
        || cat.any(tokens, cat.on_words())
        || cat.any(tokens, cat.off_words())
        || cat.any(tokens, cat.laundry_machines())
        || cat.any(tokens, cat.status_words())
    {
        return true;
    }
    if (tokens.windows(2).any(|w| matches!((w[0].as_str(), w[1].as_str()), ("was", "laeuft") | ("was", "spielt") | ("wie", "laut")))
        || tokens.windows(3).any(|w| matches!((w[0].as_str(), w[1].as_str(), w[2].as_str()), ("what", "s", "playing")))
        || tokens.iter().any(|t| {
            t.contains("volume")
                || matches!(
                    t.as_str(),
                    "queue"
                        | "warteschlange"
                        | "lautstaerke"
                        | "lauter"
                        | "leiser"
                        | "louder"
                        | "quieter"
                        | "stumm"
                        | "lautlos"
                        | "mute"
                        | "unmute"
                )
        }))
        && home.entities.iter().any(|entity| entity.domain == "media_player")
    {
        return true;
    }
    let area_hit = if let Some(index) = home.label_index.as_ref().filter(|idx| idx.areas_fresh(&home.areas)) {
        tokens.iter().any(|token| {
            !token.is_empty()
                && (index.area_compact_set.contains(token.as_str())
                    || (token.len() >= 6
                        && index.area_compact_set.iter().any(|area| {
                            area.len() >= 3 && token.starts_with(area.as_str()) && is_device_suffix(&token[area.len()..], cat)
                        })))
        })
    } else {
        home.areas.iter().any(|area| {
            std::iter::once(compact(&area.area_id))
                .chain(std::iter::once(compact(&area.name)))
                .chain(area.aliases.iter().map(|alias| compact(alias)))
                .any(|name| {
                    !name.is_empty()
                        && tokens.iter().any(|token| {
                            token == &name
                                || (token.len() >= 6
                                    && name.len() >= 3
                                    && token.starts_with(&name)
                                    && is_device_suffix(&token[name.len()..], cat))
                        })
                })
        })
    };
    if area_hit {
        return true;
    }
    let floor_hit = if let Some(index) = home.label_index.as_ref().filter(|idx| idx.floors_fresh(&home.floors)) {
        index.floors.iter().any(|floor| {
            floor.compact_labels.iter().any(|name| !name.is_empty() && tokens.iter().any(|token| token == name || token_hit(tokens, name)))
        })
    } else {
        home.floors.iter().any(|floor| {
            std::iter::once(compact(&floor.floor_id))
                .chain(std::iter::once(compact(&floor.name)))
                .chain(floor.aliases.iter().map(|alias| compact(alias)))
                .any(|name| !name.is_empty() && tokens.iter().any(|token| token == &name || token_hit(tokens, &name)))
        })
    };
    if floor_hit {
        return true;
    }
    if let Some(index) = home.label_index.as_ref().filter(|idx| idx.entities_fresh(&home.entities)) {
        return tokens.iter().any(|token| {
            token.len() > 3
                && !cat.is_question_start(token)
                && !cat.is_question_word(token)
                && (index
                    .mention_by_token
                    .get(token.as_str())
                    .is_some_and(|rows| rows.iter().any(|&idx| home.entities.get(idx).is_some_and(|e| assist_visible(e, home))))
                    || (token.len() >= 6 && home.entities.iter().any(|e| assist_visible(e, home) && compact(&e.name) == token.as_str())))
        });
    }
    home.entities.iter().filter(|entity| assist_visible(entity, home)).any(|entity| {
        let name = fold_umlaut(&entity.name);
        let joined = compact(&entity.name);
        tokens.iter().any(|token| {
            token.len() > 3
                && !cat.is_question_start(token)
                && !cat.is_question_word(token)
                && (token == &joined
                    || name.split([' ', '_']).any(|part| part == token)
                    || entity.aliases.iter().any(|alias| alias == token))
        })
    })
}

fn is_device_suffix(raw: &str, cat: &crate::lang::Catalog) -> bool {
    let trimmed = raw.strip_prefix('n').or_else(|| raw.strip_prefix('s')).unwrap_or(raw);
    for candidate in [raw, trimmed] {
        if candidate.is_empty() {
            continue;
        }
        let slice = [candidate.to_string()];
        if cat.any(&slice, cat.light_nouns())
            || cat.any(&slice, cat.climate_nouns())
            || cat.any(&slice, cat.cover_nouns())
            || cat.any(&slice, cat.fan_nouns())
            || cat.any(&slice, cat.lock_nouns())
            || cat.any(&slice, cat.vacuum_nouns())
            || cat.any(&slice, cat.media_nouns())
        {
            return true;
        }
    }
    false
}

pub(crate) fn light_rooms_for_clarify(home: &HomeGraph) -> Vec<String> {
    home.areas
        .iter()
        .filter(|area| !crate::home::policy::is_whole_home(area))
        .filter(|area| {
            home.entities.iter().any(|entity| {
                assist_visible(entity, home) && is_light_like(entity, &catalog()) && entity.area.as_deref() == Some(area.area_id.as_str())
            })
        })
        .map(|area| area.area_id.clone())
        .collect()
}
