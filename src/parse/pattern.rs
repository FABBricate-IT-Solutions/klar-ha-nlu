//! Language-agnostic No-Code concept & slot pattern matcher.
//!
//! Patterns live inside `CustomSentence.phrase` using `{...}` concept blocks
//! (e.g. `kino {area} {verb:on}` or `{verb:set} {domain} {area} {number:brightness}`).
//! When no custom sentence contains `{`, matching short-circuits immediately with
//! zero overhead on the core NLU benchmark hot path.

use crate::home::expose::assist_visible;
use crate::lang::{Catalog, VerbKind};
use crate::parse::normalize::fold_umlaut;
use crate::types::{known_intent, CustomSentence, HomeGraph, Intent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VerbGroup {
    On,
    Off,
    Toggle,
    Open,
    Close,
    Up,
    Down,
    Set,
    Query,
    Play,
    Pause,
    Stop,
    Lock,
    Unlock,
}

impl VerbGroup {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            "toggle" => Some(Self::Toggle),
            "open" => Some(Self::Open),
            "close" => Some(Self::Close),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "set" => Some(Self::Set),
            "query" => Some(Self::Query),
            "play" => Some(Self::Play),
            "pause" => Some(Self::Pause),
            "stop" => Some(Self::Stop),
            "lock" => Some(Self::Lock),
            "unlock" => Some(Self::Unlock),
            _ => None,
        }
    }

    fn matches(self, kind: VerbKind) -> bool {
        match self {
            Self::On => matches!(kind, VerbKind::On | VerbKind::OnParticle | VerbKind::Switch | VerbKind::Make),
            Self::Off => matches!(kind, VerbKind::Off),
            Self::Toggle => matches!(kind, VerbKind::Toggle),
            Self::Open => matches!(kind, VerbKind::Open | VerbKind::OpenDoor | VerbKind::Auf),
            Self::Close => matches!(kind, VerbKind::Close | VerbKind::Lower | VerbKind::CloseLock),
            Self::Up => matches!(kind, VerbKind::Up),
            Self::Down => matches!(kind, VerbKind::Down | VerbKind::Dim),
            Self::Set => matches!(kind, VerbKind::Set | VerbKind::Make),
            Self::Query => matches!(kind, VerbKind::Query),
            Self::Play => matches!(kind, VerbKind::Play | VerbKind::Playback),
            Self::Pause => matches!(kind, VerbKind::Pause),
            Self::Stop => matches!(kind, VerbKind::Stop),
            Self::Lock => matches!(kind, VerbKind::Lock | VerbKind::CloseLock),
            Self::Unlock => matches!(kind, VerbKind::Unlock),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PatternNode {
    Verb(VerbGroup),
    Area,
    Floor,
    Entity,
    Domain,
    Number { slot: Option<String> },
    Color,
    Any { slot: Option<String> },
    Literal(Vec<String>),
}

/// Fast-path check: true only when a phrase uses `{...}` concept/slot blocks.
pub(crate) fn has_pattern_blocks(phrase: &str) -> bool {
    phrase.contains('{')
}

/// Remove `{...}` placeholders so ASR boost only extracts literal vocabulary words.
pub(crate) fn strip_pattern_placeholders(phrase: &str) -> String {
    if !has_pattern_blocks(phrase) {
        return phrase.to_string();
    }
    let mut out = String::with_capacity(phrase.len());
    let mut depth = 0usize;
    for ch in phrase.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Validate `{...}` syntax in a custom phrase. Plain literal phrases always pass.
pub fn validate_pattern_phrase(phrase: &str) -> Result<(), String> {
    if !has_pattern_blocks(phrase) && !phrase.contains('}') {
        return Ok(());
    }
    let nodes = compile_pattern(phrase)?;
    if nodes.is_empty() {
        return Err("pattern has no matchable blocks".into());
    }
    if nodes.iter().all(|node| matches!(node, PatternNode::Any { .. })) {
        return Err("pattern needs at least one anchor or concept block".into());
    }
    Ok(())
}

pub(crate) fn compile_pattern(phrase: &str) -> Result<Vec<PatternNode>, String> {
    let mut nodes = Vec::new();
    let mut rest = phrase.trim();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('{') {
            let end = after.find('}').ok_or_else(|| "unclosed '{' in pattern".to_string())?;
            let inner = &after[..end];
            if inner.contains('{') {
                return Err("nested '{' is not supported in pattern".into());
            }
            nodes.push(parse_block(inner.trim())?);
            rest = after[end + 1..].trim_start();
        } else if rest.starts_with('}') {
            return Err("unexpected '}' in pattern".into());
        } else {
            let end = rest.find(|c: char| c.is_whitespace() || c == '{' || c == '}').unwrap_or(rest.len());
            let alts: Vec<String> = rest[..end].split('|').map(|p| fold_umlaut(p.trim())).filter(|p| !p.is_empty()).collect();
            if !alts.is_empty() {
                nodes.push(PatternNode::Literal(alts));
            }
            rest = rest[end..].trim_start();
        }
    }
    Ok(nodes)
}

fn parse_block(raw: &str) -> Result<PatternNode, String> {
    if raw.is_empty() {
        return Err("empty '{}' block".into());
    }
    let lowered = raw.to_ascii_lowercase();
    let (kind, arg) = lowered.split_once(':').map_or((lowered.as_str(), None), |(k, a)| (k.trim(), Some(a.trim())));
    match kind {
        "verb" => Ok(PatternNode::Verb(arg.and_then(VerbGroup::parse).ok_or_else(|| format!("unknown verb concept '{{{raw}}}'"))?)),
        "area" if arg.is_none() => Ok(PatternNode::Area),
        "floor" if arg.is_none() => Ok(PatternNode::Floor),
        "entity" if arg.is_none() => Ok(PatternNode::Entity),
        "domain" if arg.is_none() => Ok(PatternNode::Domain),
        "color" if arg.is_none() => Ok(PatternNode::Color),
        "number" => Ok(PatternNode::Number { slot: arg.map(validate_slot_name).transpose()? }),
        "any" => Ok(PatternNode::Any { slot: arg.map(validate_slot_name).transpose()? }),
        _ => Err(format!("unknown pattern block '{{{raw}}}'")),
    }
}

fn validate_slot_name(name: &str) -> Result<String, String> {
    if !name.is_empty() && name.len() <= 32 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        Ok(name.to_string())
    } else {
        Err(format!("invalid slot name '{name}'"))
    }
}

/// Match user-authored concept/slot patterns across any of Klar's 67 languages.
pub(crate) fn match_patterns(tokens: &[String], custom: &[CustomSentence], home: &HomeGraph, catalog: &Catalog) -> Option<Intent> {
    // Zero-overhead fast path when no rule uses concept blocks.
    if custom.is_empty() || tokens.is_empty() || !custom.iter().any(|row| has_pattern_blocks(&row.phrase)) {
        return None;
    }

    let folded: Vec<String> = tokens.iter().map(|token| fold_umlaut(token)).collect();
    let mut best: Option<(usize, Intent)> = None;

    for rule in custom {
        if !has_pattern_blocks(&rule.phrase) {
            continue;
        }
        if !known_intent(&rule.intent) && !home.registered_intents.iter().any(|name| name == &rule.intent) {
            continue;
        }
        let Ok(nodes) = compile_pattern(&rule.phrase) else {
            continue;
        };
        if nodes.is_empty() {
            continue;
        }

        let matched = match_in_order(&nodes, &folded, home, catalog, &rule.intent)
            .or_else(|| match_flexible_order(&nodes, &folded, home, catalog, &rule.intent));

        if let Some((specificity, captured)) = matched {
            let mut intent = Intent::new(&rule.intent);
            for (k, v) in &rule.slots {
                intent = intent.with(k, v);
            }
            for (k, v) in captured {
                if intent.slot(&k).is_none() {
                    intent = intent.with(k, v);
                }
            }
            if intent.slot("domain").is_none() && intent.slot("entity_id").is_none() {
                if let Some(domain) = default_intent_domain(&rule.intent) {
                    intent = intent.with("domain", domain);
                }
            }
            let replace = best.as_ref().is_none_or(|(prev, _)| specificity > *prev);
            if replace {
                best = Some((specificity, intent));
            }
        }
    }

    best.map(|(_, intent)| intent)
}

fn match_in_order(
    nodes: &[PatternNode],
    tokens: &[String],
    home: &HomeGraph,
    catalog: &Catalog,
    intent_name: &str,
) -> Option<(usize, Vec<(String, String)>)> {
    let mut slots = Vec::new();
    let mut cursor = 0usize;
    let mut matched_tokens = 0usize;

    for (idx, node) in nodes.iter().enumerate() {
        cursor = skip_glue(tokens, cursor, catalog);
        if cursor >= tokens.len() {
            return None;
        }
        if let PatternNode::Any { slot } = node {
            let next_node = nodes.get(idx + 1);
            let start = cursor;
            let mut end = tokens.len();
            if let Some(anchor) = next_node {
                end = (start + 1..tokens.len()).find(|&pos| try_match_node(anchor, tokens, pos, home, catalog, intent_name).is_some())?;
            }
            let slice = &tokens[start..end];
            if slice.is_empty() {
                return None;
            }
            let target = slot.clone().unwrap_or_else(|| default_any_slot(intent_name).to_string());
            slots.push((target, slice.join(" ")));
            matched_tokens += slice.len();
            cursor = end;
            continue;
        }

        let (span_len, mut extracted) = try_match_node(node, tokens, cursor, home, catalog, intent_name)?;
        slots.append(&mut extracted);
        matched_tokens += span_len;
        cursor += span_len;
    }

    cursor = skip_glue(tokens, cursor, catalog);
    if cursor != tokens.len() {
        return None;
    }
    Some((matched_tokens * 10 + nodes.len(), slots))
}

/// Language-order-independent matching (e.g. EN "turn on light in kitchen" vs DE "licht in küche an").
/// Only applies to patterns without `{any}` so every spoken content word must be accounted for.
fn match_flexible_order(
    nodes: &[PatternNode],
    tokens: &[String],
    home: &HomeGraph,
    catalog: &Catalog,
    intent_name: &str,
) -> Option<(usize, Vec<(String, String)>)> {
    if nodes.iter().any(|node| matches!(node, PatternNode::Any { .. })) {
        return None;
    }
    let mut used = vec![false; tokens.len()];
    let mut slots = Vec::new();
    let mut matched_tokens = 0usize;

    // Match multi-word / specific anchors first (entities, areas, floors, literals, domains, colors, numbers, verbs).
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| node_priority(&nodes[i]));

    for idx in order {
        let node = &nodes[idx];
        let mut hit = None;
        for pos in 0..tokens.len() {
            if used[pos] {
                continue;
            }
            if let Some((span_len, extracted)) = try_match_node(node, tokens, pos, home, catalog, intent_name) {
                if (pos..pos + span_len).all(|k| !used[k]) {
                    hit = Some((pos, span_len, extracted));
                    break;
                }
            }
        }
        let (pos, span_len, mut extracted) = hit?;
        for flag in &mut used[pos..pos + span_len] {
            *flag = true;
        }
        slots.append(&mut extracted);
        matched_tokens += span_len;
    }

    // Reject if any non-glue content word was left unexplained.
    for (idx, token) in tokens.iter().enumerate() {
        if !used[idx] && !is_glue_token(token, catalog) {
            return None;
        }
    }

    Some((matched_tokens * 8 + nodes.len(), slots))
}

fn node_priority(node: &PatternNode) -> u8 {
    match node {
        PatternNode::Entity => 0,
        PatternNode::Area => 1,
        PatternNode::Floor => 2,
        PatternNode::Literal(_) => 3,
        PatternNode::Domain => 4,
        PatternNode::Color => 5,
        PatternNode::Number { .. } => 6,
        PatternNode::Verb(_) => 7,
        PatternNode::Any { .. } => 8,
    }
}

fn try_match_node(
    node: &PatternNode,
    tokens: &[String],
    pos: usize,
    home: &HomeGraph,
    catalog: &Catalog,
    intent_name: &str,
) -> Option<(usize, Vec<(String, String)>)> {
    let token = tokens.get(pos)?;
    match node {
        PatternNode::Verb(group) => {
            let kind = catalog.verb(token)?;
            group.matches(kind).then_some((1, Vec::new()))
        }
        PatternNode::Domain => {
            // Try 2-word domain phrase first, then 1-word token.
            if let Some(next) = tokens.get(pos + 1) {
                let pair = format!("{token} {next}");
                if let Some(&domain) = catalog.domain_map.get(pair.as_str()) {
                    return Some((2, vec![("domain".into(), domain.into())]));
                }
            }
            catalog.domain_map.get(token.as_str()).map(|&domain| (1, vec![("domain".into(), domain.into())]))
        }
        PatternNode::Color => {
            if let Some(next) = tokens.get(pos + 1) {
                let pair = format!("{token} {next}");
                if let Some(color) = catalog.color(&pair) {
                    return Some((2, vec![("color".into(), color.into())]));
                }
            }
            catalog.color(token).map(|color| (1, vec![("color".into(), color.into())]))
        }
        PatternNode::Number { slot } => {
            let value = parse_number_token(token, catalog)?;
            let target = slot.clone().unwrap_or_else(|| default_number_slot(intent_name).to_string());
            Some((1, vec![(target, value)]))
        }
        PatternNode::Area => match_span(tokens, pos, 4, |cand| {
            home.areas
                .iter()
                .find(|a| matches_labels(cand, &[&a.name, &a.area_id], &a.aliases))
                .map(|a| vec![("area".into(), a.area_id.clone())])
        }),
        PatternNode::Floor => match_span(tokens, pos, 4, |cand| {
            home.floors
                .iter()
                .find(|f| matches_labels(cand, &[&f.name, &f.floor_id], &f.aliases))
                .map(|f| vec![("floor".into(), f.floor_id.clone())])
        }),
        PatternNode::Entity => match_span(tokens, pos, 5, |cand| {
            home.entities
                .iter()
                .find(|e| assist_visible(e, home) && matches_labels(cand, &[&e.name], &e.aliases))
                .map(|e| vec![("entity_id".into(), e.entity_id.clone()), ("domain".into(), e.domain.clone())])
        }),
        PatternNode::Literal(alts) => alts.iter().any(|alt| alt == token).then_some((1, Vec::new())),
        PatternNode::Any { .. } => None,
    }
}

fn match_span(
    tokens: &[String],
    pos: usize,
    max_words: usize,
    probe: impl Fn(&str) -> Option<Vec<(String, String)>>,
) -> Option<(usize, Vec<(String, String)>)> {
    let max_len = (tokens.len() - pos).min(max_words);
    for len in (1..=max_len).rev() {
        let candidate = tokens[pos..pos + len].join(" ");
        if let Some(slots) = probe(&candidate) {
            return Some((len, slots));
        }
    }
    None
}

fn matches_labels(candidate: &str, primary: &[&str], aliases: &[String]) -> bool {
    primary.iter().copied().chain(aliases.iter().map(String::as_str)).any(|raw| {
        let folded = fold_umlaut(raw);
        !folded.is_empty() && folded == candidate
    })
}

fn parse_number_token(token: &str, catalog: &Catalog) -> Option<String> {
    let cleaned = token.trim_end_matches('%').replace(',', ".");
    if let Ok(int_val) = cleaned.parse::<i32>() {
        return Some(int_val.to_string());
    }
    if let Ok(float_val) = cleaned.parse::<f64>() {
        if float_val.is_finite() {
            return Some(cleaned);
        }
    }
    catalog.number(token).map(|n| n.to_string())
}

fn default_intent_domain(intent_name: &str) -> Option<&'static str> {
    match intent_name {
        "HassLightSet" => Some("light"),
        "HassClimateSetTemperature" | "HassClimateGetTemperature" => Some("climate"),
        "HassFanSetSpeed" => Some("fan"),
        "HassSetPosition" => Some("cover"),
        "HassMediaPause" | "HassMediaUnpause" | "HassMediaNext" | "HassSetVolume" | "HassSetVolumeRelative" => Some("media_player"),
        "HassVacuumStart" | "HassVacuumReturnToBase" => Some("vacuum"),
        _ => None,
    }
}

fn default_number_slot(intent_name: &str) -> &'static str {
    match intent_name {
        "HassClimateSetTemperature" => "temperature",
        "HassLightSet" => "brightness",
        "HassFanSetSpeed" => "percentage",
        "HassSetPosition" => "position",
        "HassSetVolume" => "volume_level",
        _ => "value",
    }
}

fn default_any_slot(intent_name: &str) -> &'static str {
    match intent_name {
        "HassListAddItem" | "HassListCompleteItem" | "HassListRemoveItem" => "item",
        "HassCalendarCreateEvent" => "summary",
        _ => "text",
    }
}

fn skip_glue(tokens: &[String], mut cursor: usize, catalog: &Catalog) -> usize {
    while let Some(token) = tokens.get(cursor) {
        if is_glue_token(token, catalog) {
            cursor += 1;
        } else {
            break;
        }
    }
    cursor
}

const GLUE_WORDS: &[&str] = &[
    "in", "im", "am", "auf", "zum", "zur", "der", "die", "das", "den", "dem", "des", "ein", "eine", "the", "a", "to", "at", "of", "for",
    "on", "le", "la", "les", "du", "au", "aux", "dans", "el", "los", "las", "en", "al", "prozent", "percent", "grad", "degrees",
];

fn is_glue_token(token: &str, catalog: &Catalog) -> bool {
    catalog.is_filler(token) || catalog.is_particle(token) || GLUE_WORDS.contains(&token)
}

#[cfg(test)]
#[path = "pattern_tests.rs"]
mod tests;
