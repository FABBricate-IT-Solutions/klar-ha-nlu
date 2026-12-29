use crate::home::expose::assist_visible;
use crate::home::policy::{is_infra, is_infra_light, is_whole_home};
use crate::home::roles::is_light_like;
use crate::lang::catalog;
use crate::lang::VerbKind;
use crate::parse::action::Action;
use crate::parse::all_lights::{every_light, room_light_steps};
use crate::parse::clause_area::area_slots;
use crate::parse::infer::{
    bind_domain, color_word, cover_halfway_position, except_focus, except_tail, light_level, mentions_lamp_fixture, wants_all_lights,
    LightLevel,
};
use crate::parse::normalize::compact;
use crate::parse::resolve::resolve;
use crate::types::{EntityRec, HomeGraph, Intent};
use std::collections::HashSet;

pub(crate) use crate::parse::quantity::{fill_pending_timer_duration, needs_timer_duration_prompt};

fn whole_home_lights(home: &HomeGraph) -> Option<&crate::types::EntityRec> {
    // Alias/label only — never a substring of entity_id (P-12).
    home.entities.iter().find(|e| {
        e.domain == "light"
            && (e.aliases.iter().any(|a| matches!(a.as_str(), "all" | "alle" | "everywhere" | "ueberall"))
                || name_is_home_wide_group(&e.name))
    })
}

fn name_is_home_wide_group(name: &str) -> bool {
    matches!(compact(name).as_str(), "all" | "alle" | "everywhere" | "ueberall" | "alllights" | "allelichter")
}

pub(crate) fn all_lights_clause(
    tokens: &[String],
    home: &HomeGraph,
    action: Action,
    number: Option<i32>,
    areas: &[String],
) -> Option<ClauseOut> {
    if !wants_all_lights(tokens) || crate::parse::compound::named_scene_or_script(tokens, home).is_some() {
        return None;
    }
    if except_tail(tokens).is_some() {
        return except_all_lights(tokens, home, action, number);
    }
    let home_wide = whole_home_lights(home);
    let rooms: Vec<&String> = areas.iter().filter(|a| home_wide.is_none_or(|e| e.area.as_deref() != Some(a.as_str()))).collect();
    if rooms.is_empty() {
        let Some(e) = home_wide else { return every_light(tokens, home, action, number) };
        return Some(ClauseOut::Intents(vec![fill_intent(action, tokens, number, Some(&e.entity_id), e.area.as_deref(), Some("light"))]));
    }
    let intents = room_light_steps(rooms.into_iter().map(String::as_str), tokens, home, action, number);
    (!intents.is_empty()).then_some(ClauseOut::Intents(intents))
}

fn except_all_lights(tokens: &[String], home: &HomeGraph, action: Action, number: Option<i32>) -> Option<ClauseOut> {
    let skip_areas = excepted_areas(tokens, home);
    let skip = if skip_areas.is_empty() { excepted_light_ids(tokens, home) } else { HashSet::new() };
    let mut intents = Vec::new();
    for area in &home.areas {
        if is_whole_home(area) || skip_areas.contains(&area.area_id) {
            continue;
        }
        let lights = area_switchable_lights(home, &area.area_id);
        if lights.is_empty() {
            continue;
        }
        if lights.iter().any(|entity| skip.contains(&entity.entity_id)) {
            for entity in lights {
                if skip.contains(&entity.entity_id) {
                    continue;
                }
                intents.push(fill_intent(action, tokens, number, Some(&entity.entity_id), None, Some("light")));
            }
            continue;
        }
        let (id, slot, dom) = area_slots(action, &area.area_id, Some("light"), home, tokens);
        let intent = fill_intent(action, tokens, number, id.as_deref(), slot.as_deref(), dom.as_deref());
        if intent.name != "Unknown" {
            intents.push(intent);
        }
    }
    (!intents.is_empty()).then_some(ClauseOut::Intents(intents))
}

fn excepted_areas(tokens: &[String], home: &HomeGraph) -> HashSet<String> {
    let Some(focus) = except_focus(tokens) else {
        return HashSet::new();
    };
    let cat = &catalog();
    if cat.any(&focus, cat.named_device())
        || cat.any(&focus, cat.light_nouns())
        || cat.any(&focus, cat.island())
        || cat.any(&focus, cat.ceiling())
        || mentions_lamp_fixture(&focus)
        || cat.any(&focus, cat.bedside())
        || cat.any(&focus, cat.pendant())
    {
        return HashSet::new();
    }
    resolve(&focus, home, Some("light")).areas.into_iter().collect()
}

fn excepted_light_ids(tokens: &[String], home: &HomeGraph) -> HashSet<String> {
    let focus = except_focus(tokens).or_else(|| except_tail(tokens).map(|tail| tail.to_vec()));
    let Some(focus) = focus else {
        return HashSet::new();
    };
    let resolved = resolve(&focus, home, Some("light"));
    let in_except =
        |entity: &EntityRec| resolved.areas.is_empty() || entity.area.as_ref().is_some_and(|area| resolved.areas.contains(area));
    let seed = resolved
        .entities
        .iter()
        .chain(resolved.ambiguous.iter())
        .find(|entity| in_except(entity))
        .or_else(|| resolved.ambiguous.iter().min_by_key(|entity| compact(&entity.name).len()))
        .or_else(|| resolved.entities.first());
    let Some(seed) = seed else {
        return HashSet::new();
    };
    let name = compact(&seed.name);
    home.entities
        .iter()
        .filter(|entity| assist_visible(entity, home) && entity.domain == "light" && compact(&entity.name) == name)
        .map(|entity| entity.entity_id.clone())
        .collect()
}

fn area_switchable_lights<'a>(home: &'a HomeGraph, area: &str) -> Vec<&'a EntityRec> {
    home.entities
        .iter()
        .filter(|entity| {
            assist_visible(entity, home)
                && is_light_like(entity, &catalog())
                && !is_infra(entity)
                && !is_infra_light(entity)
                && entity.area.as_deref() == Some(area)
                && !is_home_group_light(entity, home)
        })
        .collect()
}

pub(crate) fn is_home_group_light(entity: &EntityRec, home: &HomeGraph) -> bool {
    if entity.domain != "light" {
        return false;
    }
    name_is_home_wide_group(&entity.name)
        || entity.aliases.iter().any(|a| name_is_home_wide_group(a) || matches!(a.as_str(), "all" | "alle" | "everywhere" | "ueberall"))
        || name_has_group_conj(&entity.name)
        || entity.area.as_ref().is_some_and(|area| home.areas.iter().any(|rec| rec.area_id == *area && is_whole_home(rec)))
}

fn name_has_group_conj(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| matches!(compact(part).as_str(), "und" | "and"))
}

pub(crate) fn fill_intent(
    action: Action,
    tokens: &[String],
    number: Option<i32>,
    entity_id: Option<&str>,
    area: Option<&str>,
    domain: Option<&str>,
) -> Intent {
    let target = domain.or_else(|| entity_id.and_then(|id| id.split('.').next()));
    let action = bind_domain(action, tokens, number, target);
    let mut intent = intent_from_action(action, tokens);
    if let Some(id) = entity_id {
        intent = intent.with("entity_id", id);
    } else if let Some(a) = area {
        intent = intent.with("area", a);
    }
    if entity_id.is_none() {
        if let Some(d) = domain {
            if !matches!(
                action,
                Action::TimerStart
                    | Action::TimerAdd
                    | Action::TimerRemove
                    | Action::TimerCancel
                    | Action::TimerPause
                    | Action::ListAdd
                    | Action::ListComplete
                    | Action::ListRemove
            ) {
                intent = intent.with("domain", d);
            }
        }
    }
    match action {
        Action::SetLight => {
            // Colour and brightness may both be spoken ("rot und 30 Prozent").
            if let Some(c) = color_word(tokens) {
                intent = intent.with("color", c);
            }
            if let Some(n) = number {
                intent = intent.with("brightness", n.to_string());
            } else if let Some(level) = light_level(tokens) {
                intent = match level {
                    LightLevel::Absolute(n) => intent.with("brightness", n.to_string()),
                    LightLevel::Step(step) => intent.with("brightness_step", step),
                };
            }
        }
        Action::SetTemp => {
            if let Some(step) = crate::parse::quantity::temperature_step(tokens) {
                intent = intent.with("temperature_step", crate::parse::quantity::format_quantity(step));
            } else if let Some(temp) = crate::parse::quantity::absolute_temperature(tokens) {
                intent = intent.with("temperature", crate::parse::quantity::format_quantity(temp));
            } else if let Some(n) = number {
                intent = intent.with("temperature", n.to_string());
            }
        }
        Action::FanSpeed => {
            if let Some(n) = number {
                intent = intent.with("percentage", n.to_string());
            }
        }
        Action::CoverSet => {
            if let Some(n) = number.or_else(|| cover_halfway_position(tokens)) {
                intent = intent.with("position", n.to_string());
            }
        }
        Action::TimerStart | Action::TimerAdd | Action::TimerRemove => {
            if crate::parse::quantity::extract_duration(tokens).is_some() {
                intent = crate::parse::quantity::apply_duration(intent, tokens);
            } else if let Some(n) = number.map(|n| if matches!(action, Action::TimerRemove) { n.abs() } else { n }).filter(|n| *n > 0) {
                intent = intent.with(crate::parse::quantity::timer_unit(tokens), n.to_string());
            }
        }
        Action::ListAdd | Action::ListComplete | Action::ListRemove => {
            if let Some(item) = list_item(tokens, None, action) {
                intent = intent.with("item", item);
            }
            if entity_id.is_none() {
                intent = intent.with("name", "shopping_list");
            }
        }
        _ => {}
    }
    intent
}

/// One intent per list entry so "milk and eggs" becomes two adds (P-18).
pub(crate) fn fill_list_intents(action: Action, tokens: &[String], target: Option<&EntityRec>) -> Vec<Intent> {
    let items = list_items(tokens, target, action);
    if items.is_empty() {
        let mut intent = intent_from_action(action, tokens);
        if let Some(entity) = target {
            intent = intent.with("entity_id", &entity.entity_id);
        } else {
            intent = intent.with("name", "shopping_list");
        }
        return vec![intent];
    }
    items
        .into_iter()
        .map(|item| {
            let mut intent = intent_from_action(action, tokens);
            if let Some(entity) = target {
                intent = intent.with("entity_id", &entity.entity_id);
            } else {
                intent = intent.with("name", "shopping_list");
            }
            intent.with("item", item)
        })
        .collect()
}

fn list_items(tokens: &[String], target: Option<&EntityRec>, action: Action) -> Vec<String> {
    let Some(joined) = list_item(tokens, target, action) else {
        return Vec::new();
    };
    if !matches!(action, Action::ListAdd) {
        return vec![joined];
    }
    split_list_entries(&joined)
}

fn split_list_entries(joined: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut buf = String::new();
    for word in joined.split_whitespace() {
        if catalog().is_conj(word) {
            let item = buf.trim().to_string();
            if !item.is_empty() {
                entries.push(item);
            }
            buf.clear();
            continue;
        }
        if !buf.is_empty() {
            buf.push(' ');
        }
        buf.push_str(word);
    }
    let item = buf.trim().to_string();
    if !item.is_empty() {
        entries.push(item);
    }
    if entries.is_empty() {
        vec![joined.to_string()]
    } else {
        entries
    }
}

fn list_item(tokens: &[String], target: Option<&EntityRec>, action: Action) -> Option<String> {
    let cat = &catalog();
    // Keep "take out" inside an add item; strip remove verbs only for remove/complete (P-18).
    let strip_remove = matches!(action, Action::ListComplete | Action::ListRemove);
    let words: Vec<&str> = without_list_link(tokens)
        .filter(|token| {
            if strip_remove && (*token == "out" || *token == "raus") {
                return false;
            }
            let skip_verb = matches!(cat.verb(token), Some(VerbKind::Add | VerbKind::ListComplete | VerbKind::Stop | VerbKind::List))
                || (strip_remove && matches!(cat.verb(token), Some(VerbKind::ListRemove)));
            !(cat.list_skip().contains(token)
                || cat.list_nouns().contains(token)
                || cat.shopping_names().contains(token)
                || skip_verb
                || target.is_some_and(|entity| target_label_token(token, entity)))
        })
        .collect();
    if words.is_empty() {
        None
    } else {
        Some(words.join(" "))
    }
}

/// Prepositions that tie an item to its list: "lait à la liste", "pain sur la liste". They
/// go only right before the list, so "brosse à dents" stays whole.
const LIST_LINKS: &[&str] = &["a", "sur"];

fn without_list_link(tokens: &[String]) -> impl Iterator<Item = &str> {
    let cat = &catalog();
    let listed = tokens.iter().position(|token| cat.list_nouns().contains(token.as_str())).unwrap_or(0);
    let link = tokens[..listed].iter().rposition(|token| !cat.is_filler(token)).filter(|at| LIST_LINKS.contains(&tokens[*at].as_str()));
    tokens.iter().enumerate().filter(move |(at, _)| Some(*at) != link).map(|(_, token)| token.as_str())
}

fn target_label_token(token: &str, entity: &EntityRec) -> bool {
    let token = compact(token);
    std::iter::once(&entity.name)
        .chain(entity.aliases.iter())
        .chain(entity.tags.iter())
        .flat_map(|label| std::iter::once(compact(label)).chain(label.split(|character: char| !character.is_alphanumeric()).map(compact)))
        .filter(|label| !label.is_empty())
        .any(|label| token == label || catalog().list_nouns().iter().any(|suffix| token == format!("{label}{}", compact(suffix))))
}

pub(crate) fn intent_from_action(action: Action, tokens: &[String]) -> Intent {
    match action {
        Action::On => Intent::new("HassTurnOn"),
        Action::Off => Intent::new("HassTurnOff"),
        Action::Toggle => Intent::new("HassToggle"),
        Action::SetLight => Intent::new("HassLightSet"),
        Action::SetTemp => Intent::new("HassClimateSetTemperature"),
        Action::GetState => {
            if catalog().any(tokens, catalog().temp_query()) {
                Intent::new("HassClimateGetTemperature")
            } else {
                Intent::new("HassGetState")
            }
        }
        Action::MediaPause => Intent::new("HassMediaPause"),
        Action::MediaPlay => Intent::new("HassMediaUnpause"),
        Action::MediaNext => Intent::new("HassMediaNext"),
        Action::MediaMute => Intent::new("HassMediaPlayerMute"),
        Action::FanSpeed => Intent::new("HassFanSetSpeed"),
        Action::VacuumStart => Intent::new("HassVacuumStart"),
        Action::VacuumDock => Intent::new("HassVacuumReturnToBase"),
        Action::Scene => Intent::new("HassTurnOn").with("domain", "scene"),
        Action::CoverOpen => Intent::new("HassTurnOn").with("domain", "cover"),
        Action::CoverClose => Intent::new("HassTurnOff").with("domain", "cover"),
        Action::CoverSet => Intent::new("HassSetPosition").with("domain", "cover"),
        Action::CoverStop => Intent::new("HassStopMoving").with("domain", "cover"),
        Action::Lock => Intent::new("HassTurnOn").with("domain", "lock"),
        Action::Unlock => Intent::new("HassTurnOff").with("domain", "lock"),
        Action::TimerStart => Intent::new("HassStartTimer"),
        Action::TimerAdd => Intent::new("HassIncreaseTimer"),
        Action::TimerRemove => Intent::new("HassDecreaseTimer"),
        Action::TimerCancel => Intent::new("HassCancelTimer"),
        Action::TimerPause => Intent::new("HassPauseTimer"),
        Action::ListAdd => Intent::new("HassListAddItem"),
        Action::ListComplete => Intent::new("HassListCompleteItem"),
        Action::ListRemove => Intent::new("HassListRemoveItem"),
        Action::ClarifyWrong => Intent::new("Unknown"),
    }
}

pub(crate) fn intent_with_entity(mut intent: Intent, entity_id: &str) -> Intent {
    if intent.slot("entity_id").is_none() {
        intent = intent.with("entity_id", entity_id);
    }
    intent
}

pub(crate) fn pick_singular_lamp(tokens: &[String], home: &HomeGraph, areas: &[String]) -> Option<String> {
    if !catalog().wants_singular_lamp(tokens) {
        return None;
    }
    let lamps: Vec<&str> = home
        .entities
        .iter()
        .filter(|e| assist_visible(e, home))
        .filter(|e| {
            e.domain == "light"
                && e.area.as_ref().is_some_and(|a| areas.contains(a))
                && (e.entity_id.contains("lamp") || e.aliases.iter().any(|a| a.contains("lamp") || a.contains("lampe")))
        })
        .map(|e| e.entity_id.as_str())
        .collect();
    (lamps.len() == 1).then(|| lamps[0].to_string())
}

#[derive(Debug, Clone)]
pub(crate) enum ClauseOut {
    Intents(Vec<Intent>),
    Clarify(Vec<String>, Intent),
}

pub(crate) fn timer_clause(
    tokens: &[String],
    home: &HomeGraph,
    action: Action,
    number: Option<i32>,
    domain: Option<&str>,
) -> Option<ClauseOut> {
    if domain != Some("timer") {
        return None;
    }
    let mut intents: Vec<Intent> = crate::parse::resolve::pick_timers(tokens, home)
        .iter()
        .map(|id| fill_intent(action, tokens, number, Some(id), None, Some("timer")))
        .collect();
    if matches!(action, Action::TimerStart) && number.is_none() {
        if intents.is_empty() {
            intents.push(fill_intent(action, tokens, None, None, None, None));
        }
        intents.retain(|i| i.name != "Unknown");
        return (!intents.is_empty()).then_some(ClauseOut::Intents(intents));
    }
    let start = matches!(action, Action::TimerStart | Action::TimerAdd | Action::TimerRemove) && number.is_some();
    if intents.is_empty() && (start || matches!(action, Action::TimerCancel | Action::TimerPause)) {
        intents.push(fill_intent(action, tokens, number, None, None, None));
    }
    intents.retain(|i| i.name != "Unknown");
    (!intents.is_empty()).then_some(ClauseOut::Intents(intents))
}

pub(crate) fn laundry_switch_clause(
    tokens: &[String],
    home: &HomeGraph,
    action: Action,
    number: Option<i32>,
    domain: Option<&str>,
) -> Option<ClauseOut> {
    if domain != Some("switch") || !matches!(action, Action::On | Action::Off | Action::Toggle) {
        return None;
    }
    if !catalog().any(tokens, catalog().laundry_area()) {
        return None;
    }
    if catalog().any(tokens, catalog().laundry_machines()) {
        return None;
    }
    let areas = crate::home::policy::laundry_areas(home, &catalog());
    let area = areas.first()?.as_str();
    let switches: Vec<String> = home
        .entities
        .iter()
        .filter(|e| e.domain == "switch" && e.area.as_deref().is_some_and(|a| areas.iter().any(|id| id == a)))
        .map(|e| e.entity_id.clone())
        .collect();
    if switches.len() < 2 {
        return None;
    }
    let plural = catalog().any(tokens, catalog().switch_plural()) || catalog().any(tokens, catalog().all_words());
    let one = tokens.iter().any(|t| t == "switch") && !plural;
    if !one && !plural && catalog().any(tokens, catalog().start_words()) && !catalog().any(tokens, catalog().on_words()) {
        return None;
    }
    if !one && !plural {
        return Some(ClauseOut::Clarify(switches, intent_from_action(action, tokens).with("area", area).with("domain", "switch")));
    }
    let id = one.then(|| switches.iter().find(|id| catalog().laundry_machines().iter().any(|m| id.contains(m))).cloned()).flatten();
    Some(ClauseOut::Intents(vec![fill_intent(action, tokens, number, id.as_deref(), Some(area), Some("switch"))]))
}

#[cfg(test)]
#[path = "slots_tests.rs"]
mod tests;
