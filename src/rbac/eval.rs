//! Deterministic multi-role RBAC evaluator with full explain trace.

use super::types::{PermEffect, RbacConfig, RbacRole, TimeSchedule, BUILTIN_USER_ROLE_ID, UNKNOWN_SPEAKER_ID};
use crate::parse::normalize::fold_umlaut;
use crate::types::{HomeGraph, Intent, IntentPlan};
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EffectiveRoleRef {
    pub id: String,
    pub name: String,
    pub color: String,
    /// `"direct"`, `"group:<name>"`, `"default"`, or `"unknown_speaker"`.
    pub via: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RbacDecision {
    pub effect: PermEffect,
    pub allowed: bool,
    pub effective_roles: Vec<EffectiveRoleRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_role_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_role_name: Option<String>,
    pub source: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct EvalQuery<'a> {
    pub user_id: Option<&'a str>,
    pub intent: Option<&'a str>,
    pub domain: Option<&'a str>,
    pub area: Option<&'a str>,
    pub floor: Option<&'a str>,
    pub entity_id: Option<&'a str>,
    pub capability: Option<&'a str>,
    pub area_wide: bool,
}

/// Resolve every role active for `user_id` (direct bindings + group memberships, falling back to `default_role_id`).
pub fn resolve_user_roles<'a>(config: &'a RbacConfig, user_id: Option<&str>) -> Vec<(&'a RbacRole, EffectiveRoleRef)> {
    let by_id: BTreeMap<&str, &'a RbacRole> = config.roles.iter().map(|r| (r.id.as_str(), r)).collect();
    let uid = user_id.map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(UNKNOWN_SPEAKER_ID));

    let Some(uid) = uid else {
        let fallback_id = config.unknown_speaker_role_id.as_str();
        let role = by_id.get(fallback_id).or_else(|| by_id.get(BUILTIN_USER_ROLE_ID)).copied();
        return role
            .map(|r| {
                vec![(
                    r,
                    EffectiveRoleRef { id: r.id.clone(), name: r.name.clone(), color: r.color.clone(), via: "unknown_speaker".into() },
                )]
            })
            .unwrap_or_default();
    };

    let mut out: Vec<(&'a RbacRole, EffectiveRoleRef)> = Vec::new();
    let mut seen = BTreeSet::new();

    // Direct group simulation target (`group:<id>`): evaluate the group's own assigned roles
    // (falling back to `default_role_id` when the group has no explicit roles yet).
    if let Some(raw_gid) = uid.strip_prefix("group:").map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(group) = config.groups.iter().find(|g| g.id == raw_gid || g.name.eq_ignore_ascii_case(raw_gid)) {
            for rid in &group.role_ids {
                if let Some(&role) = by_id.get(rid.as_str()) {
                    if seen.insert(role.id.as_str()) {
                        out.push((
                            role,
                            EffectiveRoleRef {
                                id: role.id.clone(),
                                name: role.name.clone(),
                                color: role.color.clone(),
                                via: format!("group:{}", group.name),
                            },
                        ));
                    }
                }
            }
        }
        if out.is_empty() {
            let fallback = by_id.get(config.default_role_id.as_str()).or_else(|| by_id.get(BUILTIN_USER_ROLE_ID)).copied();
            if let Some(role) = fallback {
                out.push((
                    role,
                    EffectiveRoleRef { id: role.id.clone(), name: role.name.clone(), color: role.color.clone(), via: "default".into() },
                ));
            }
        }
        return out;
    }

    if let Some(binding) = config.user_bindings.iter().find(|b| b.user_id == uid) {
        for rid in &binding.role_ids {
            if let Some(&role) = by_id.get(rid.as_str()) {
                if seen.insert(role.id.as_str()) {
                    out.push((
                        role,
                        EffectiveRoleRef { id: role.id.clone(), name: role.name.clone(), color: role.color.clone(), via: "direct".into() },
                    ));
                }
            }
        }
    }

    for group in &config.groups {
        if !group.member_ids.iter().any(|m| m == uid) {
            continue;
        }
        for rid in &group.role_ids {
            if let Some(&role) = by_id.get(rid.as_str()) {
                if seen.insert(role.id.as_str()) {
                    out.push((
                        role,
                        EffectiveRoleRef {
                            id: role.id.clone(),
                            name: role.name.clone(),
                            color: role.color.clone(),
                            via: format!("group:{}", group.name),
                        },
                    ));
                }
            }
        }
    }

    if out.is_empty() {
        let fallback = by_id.get(config.default_role_id.as_str()).or_else(|| by_id.get(BUILTIN_USER_ROLE_ID)).copied();
        if let Some(role) = fallback {
            out.push((
                role,
                EffectiveRoleRef { id: role.id.clone(), name: role.name.clone(), color: role.color.clone(), via: "default".into() },
            ));
        }
    }

    out
}

/// Evaluate an entire parsed `IntentPlan` for `speaker_id` against `config`.
pub fn evaluate_plan(config: &RbacConfig, speaker_id: Option<&str>, plan: &IntentPlan, home: &HomeGraph, time_zone: &str) -> RbacDecision {
    let (now_min, weekday) = current_local_clock(time_zone);
    evaluate_plan_at(config, speaker_id, plan, home, now_min, weekday)
}

pub fn evaluate_plan_at(
    config: &RbacConfig,
    speaker_id: Option<&str>,
    plan: &IntentPlan,
    home: &HomeGraph,
    now_min: u16,
    weekday: &'static str,
) -> RbacDecision {
    if !config.enabled {
        return allow_disabled(config, speaker_id);
    }
    let mut worst: Option<RbacDecision> = None;
    for step in &plan.steps {
        let decision = evaluate_intent_at(config, speaker_id, &step.intent, home, now_min, weekday);
        if decision.effect == PermEffect::Deny {
            return decision;
        }
        if worst.as_ref().is_none_or(|prev| effect_rank(decision.effect) > effect_rank(prev.effect)) {
            worst = Some(decision);
        }
    }
    worst.unwrap_or_else(|| allow_disabled(config, speaker_id))
}

pub fn evaluate_intent_at(
    config: &RbacConfig,
    speaker_id: Option<&str>,
    intent: &Intent,
    home: &HomeGraph,
    now_min: u16,
    weekday: &'static str,
) -> RbacDecision {
    let entity_id = intent.slot("entity_id");
    let entity_rec = entity_id.and_then(|eid| home.entities.iter().find(|e| e.entity_id.eq_ignore_ascii_case(eid)));
    let domain = intent
        .slot("domain")
        .or_else(|| entity_rec.map(|e| e.domain.as_str()))
        .or_else(|| entity_id.and_then(|id| id.split_once('.').map(|(d, _)| d)));
    let area = intent.slot("area").or_else(|| entity_rec.and_then(|e| e.area.as_deref()));
    let floor = intent.slot("floor").or_else(|| resolve_floor_from_area(area, home));
    let capability = capability_for_intent(&intent.name, domain);
    let area_wide =
        capability != "voice.read_status" && entity_id.is_none() && (intent.slot("area").is_some() || intent.slot("floor").is_some());

    evaluate_target_at(
        config,
        &EvalQuery {
            user_id: speaker_id,
            intent: Some(intent.name.as_str()),
            domain,
            area,
            floor,
            entity_id,
            capability: Some(capability),
            area_wide,
        },
        home,
        now_min,
        weekday,
    )
}

/// Evaluate a single explicit permission query (used by both runtime and `POST /api/v2/rbac/evaluate`).
pub fn evaluate_target(config: &RbacConfig, query: &EvalQuery<'_>, home: &HomeGraph, time_zone: &str) -> RbacDecision {
    let (now_min, weekday) = current_local_clock(time_zone);
    evaluate_target_at(config, query, home, now_min, weekday)
}

pub fn evaluate_target_at(
    config: &RbacConfig,
    query: &EvalQuery<'_>,
    home: &HomeGraph,
    now_min: u16,
    weekday: &'static str,
) -> RbacDecision {
    let resolved = resolve_user_roles(config, query.user_id);
    let effective_roles: Vec<EffectiveRoleRef> = resolved.iter().map(|(_, r)| r.clone()).collect();
    if !config.enabled {
        return RbacDecision {
            effect: PermEffect::Allow,
            allowed: true,
            effective_roles,
            matched_role_id: None,
            matched_role_name: None,
            source: "disabled".into(),
            detail: "RBAC enforcement disabled".into(),
        };
    }
    if resolved.is_empty() {
        return RbacDecision {
            effect: PermEffect::Allow,
            allowed: true,
            effective_roles,
            matched_role_id: None,
            matched_role_name: None,
            source: "default".into(),
            detail: "No roles configured".into(),
        };
    }

    // Resolve entity metadata when only entity_id was passed
    let entity_rec = query.entity_id.and_then(|eid| home.entities.iter().find(|e| e.entity_id.eq_ignore_ascii_case(eid)));
    let domain = query
        .domain
        .or_else(|| entity_rec.map(|e| e.domain.as_str()))
        .or_else(|| query.entity_id.and_then(|id| id.split_once('.').map(|(d, _)| d)));
    let area = query.area.or_else(|| entity_rec.and_then(|e| e.area.as_deref()));
    let floor = query.floor.or_else(|| resolve_floor_from_area(area, home));

    // 1. Schedule check: if ALL roles have an enabled schedule that currently blocks, deny.
    let active_roles: Vec<&RbacRole> =
        resolved.iter().map(|(r, _)| *r).filter(|role| schedule_allows(role.permissions.schedule.as_ref(), now_min, weekday)).collect();
    if active_roles.is_empty() {
        let first = resolved[0].0;
        let sched = first.permissions.schedule.as_ref();
        return RbacDecision {
            effect: PermEffect::Deny,
            allowed: false,
            effective_roles,
            matched_role_id: Some(first.id.clone()),
            matched_role_name: Some(first.name.clone()),
            source: "schedule".into(),
            detail: match sched {
                Some(s) => format!("Outside allowed time window ({}–{})", s.from, s.until),
                None => "Outside allowed time window".into(),
            },
        };
    }

    // 2. Capability check (additive across active roles; denied only if NO active role grants it).
    let mut caps_to_check: Vec<&str> = Vec::new();
    if let Some(cap) = query.capability.filter(|c| !c.is_empty()) {
        caps_to_check.push(cap);
    } else if let Some(intent) = query.intent {
        caps_to_check.push(capability_for_intent(intent, domain));
    }
    if query.area_wide {
        caps_to_check.push("voice.area_wide");
    }
    for cap in caps_to_check {
        let any_grants = active_roles.iter().any(|role| role.permissions.capabilities.get(cap).copied().unwrap_or(true));
        if !any_grants {
            let blocker = active_roles[0];
            return RbacDecision {
                effect: PermEffect::Deny,
                allowed: false,
                effective_roles,
                matched_role_id: Some(blocker.id.clone()),
                matched_role_name: Some(blocker.name.clone()),
                source: "capability".into(),
                detail: format!("Capability '{cap}' is disabled"),
            };
        }
    }

    // If this was a pure capability query with no smart-home target, we're allowed!
    if query.intent.is_none() && domain.is_none() && area.is_none() && floor.is_none() && query.entity_id.is_none() {
        let granter = query
            .capability
            .and_then(|cap| active_roles.iter().copied().find(|r| r.permissions.capabilities.get(cap).copied().unwrap_or(true)))
            .unwrap_or(active_roles[0]);
        return RbacDecision {
            effect: PermEffect::Allow,
            allowed: true,
            effective_roles,
            matched_role_id: Some(granter.id.clone()),
            matched_role_name: Some(granter.name.clone()),
            source: "capability".into(),
            detail: format!("Granted by capability in role '{}'", granter.name),
        };
    }

    // 3. Evaluate scoped target across all active roles:
    //    Explicit Deny > Explicit Allow (additive) > Explicit Confirm > most permissive default.
    let mut explicit_deny: Option<(&RbacRole, &'static str, String)> = None;
    let mut explicit_allow: Option<(&RbacRole, &'static str, String)> = None;
    let mut explicit_confirm: Option<(&RbacRole, &'static str, String)> = None;
    let mut best_default: Option<(&RbacRole, PermEffect, &'static str, String)> = None;

    for &role in &active_roles {
        let eval = eval_role_target(role, query.intent, domain, area, floor, query.entity_id, home);
        if eval.explicit {
            match eval.effect {
                PermEffect::Deny => {
                    if explicit_deny.is_none() {
                        explicit_deny = Some((role, eval.source, eval.detail));
                    }
                }
                PermEffect::Allow => {
                    if explicit_allow.is_none() {
                        explicit_allow = Some((role, eval.source, eval.detail));
                    }
                }
                PermEffect::Confirm => {
                    if explicit_confirm.is_none() {
                        explicit_confirm = Some((role, eval.source, eval.detail));
                    }
                }
            }
        } else if best_default.as_ref().is_none_or(|(_, prev, _, _)| effect_rank(eval.effect) < effect_rank(*prev)) {
            best_default = Some((role, eval.effect, eval.source, eval.detail));
        }
    }

    if let Some((role, source, detail)) = explicit_deny {
        return make_decision(PermEffect::Deny, effective_roles, role, source, detail);
    }
    if let Some((role, source, detail)) = explicit_allow {
        return make_decision(PermEffect::Allow, effective_roles, role, source, detail);
    }
    if let Some((role, source, detail)) = explicit_confirm {
        return make_decision(PermEffect::Confirm, effective_roles, role, source, detail);
    }
    if let Some((role, effect, source, detail)) = best_default {
        return make_decision(effect, effective_roles, role, source, detail);
    }

    let first = active_roles[0];
    make_decision(PermEffect::Allow, effective_roles, first, "default", "Allowed by default".into())
}

struct RoleTargetEval {
    effect: PermEffect,
    explicit: bool,
    source: &'static str,
    detail: String,
}

fn eval_role_target(
    role: &RbacRole,
    intent: Option<&str>,
    domain: Option<&str>,
    area: Option<&str>,
    floor: Option<&str>,
    entity_id: Option<&str>,
    home: &HomeGraph,
) -> RoleTargetEval {
    let p = &role.permissions;

    // Specificity 1: exact entity override
    if let Some(eid) = entity_id {
        if let Some((_, &eff)) = p.entities.iter().find(|(k, _)| k.eq_ignore_ascii_case(eid)) {
            return RoleTargetEval { effect: eff, explicit: true, source: "entity", detail: format!("Entity '{eid}' override") };
        }
    }

    // Specificity 2: exact intent override
    if let Some(intent_name) = intent {
        if let Some((_, &eff)) = p.intents.iter().find(|(k, _)| k.eq_ignore_ascii_case(intent_name)) {
            return RoleTargetEval { effect: eff, explicit: true, source: "intent", detail: format!("Intent '{intent_name}' override") };
        }
    }

    // Specificity 3: area / floor override (Deny on area/floor blocks even if domain is allowed)
    let mut area_eval: Option<(PermEffect, &'static str, String)> = None;
    if let Some(area_raw) = area {
        if let Some((k, &eff)) = lookup_area(&p.areas, area_raw, home) {
            area_eval = Some((eff, "area", format!("Area '{k}' override")));
        }
    }
    if area_eval.is_none() {
        if let Some(floor_raw) = floor {
            if let Some((k, &eff)) = lookup_floor(&p.floors, floor_raw, home) {
                area_eval = Some((eff, "floor", format!("Floor '{k}' override")));
            }
        }
    }

    // Specificity 4: domain override
    let domain_eval: Option<(PermEffect, &'static str, String)> = domain.and_then(|dom| {
        p.domains.iter().find(|(k, _)| k.eq_ignore_ascii_case(dom)).map(|(k, &eff)| (eff, "domain", format!("Domain '{k}' override")))
    });

    let has_location = area.is_some() || floor.is_some();

    // Combine explicit area + domain overrides inside the same role: Deny > Confirm > Allow
    match (area_eval, domain_eval) {
        (Some((ae, asrc, adet)), Some((de, dsrc, ddet))) => {
            if effect_rank(ae) >= effect_rank(de) {
                RoleTargetEval { effect: ae, explicit: true, source: asrc, detail: adet }
            } else {
                RoleTargetEval { effect: de, explicit: true, source: dsrc, detail: ddet }
            }
        }
        (Some((ae, asrc, adet)), None) => {
            // If the role's default domain is more restrictive AND area only allowed, combine appropriately:
            // When user explicitly allows a room (e.g. Kinderzimmer) with default_area=Deny, domain default still applies if domain is Deny.
            if ae == PermEffect::Allow && domain.is_some() && p.default_domain != PermEffect::Allow {
                RoleTargetEval {
                    effect: p.default_domain,
                    explicit: false,
                    source: "default_domain",
                    detail: format!("Default domain policy ({:?})", p.default_domain),
                }
            } else {
                RoleTargetEval { effect: ae, explicit: true, source: asrc, detail: adet }
            }
        }
        (None, Some((de, dsrc, ddet))) => {
            // If area/floor is present and role has default_area = Deny/Confirm with no explicit allow for this location,
            // return non-explicit default_area so additive multi-role room grants can compose cleanly!
            if de == PermEffect::Allow && has_location && p.default_area != PermEffect::Allow {
                RoleTargetEval {
                    effect: p.default_area,
                    explicit: false,
                    source: "default_area",
                    detail: format!("Default area policy ({:?})", p.default_area),
                }
            } else {
                RoleTargetEval { effect: de, explicit: true, source: dsrc, detail: ddet }
            }
        }
        (None, None) => {
            let area_eff = if has_location { p.default_area } else { PermEffect::Allow };
            let dom_eff = if domain.is_some() { p.default_domain } else { PermEffect::Allow };
            if effect_rank(area_eff) >= effect_rank(dom_eff) && has_location && area_eff != PermEffect::Allow {
                RoleTargetEval {
                    effect: area_eff,
                    explicit: false,
                    source: "default_area",
                    detail: format!("Default area policy ({area_eff:?})"),
                }
            } else {
                RoleTargetEval {
                    effect: dom_eff,
                    explicit: false,
                    source: "default_domain",
                    detail: format!("Default domain policy ({dom_eff:?})"),
                }
            }
        }
    }
}

fn lookup_area<'a>(areas: &'a BTreeMap<String, PermEffect>, wanted: &str, home: &HomeGraph) -> Option<(&'a str, &'a PermEffect)> {
    let want_fold = fold_umlaut(wanted);
    if let Some((k, v)) = areas.iter().find(|(k, _)| fold_umlaut(k) == want_fold) {
        return Some((k.as_str(), v));
    }
    if let Some(rec) = home.areas.iter().find(|a| fold_umlaut(&a.area_id) == want_fold || fold_umlaut(&a.name) == want_fold) {
        let id_fold = fold_umlaut(&rec.area_id);
        let name_fold = fold_umlaut(&rec.name);
        if let Some((k, v)) = areas.iter().find(|(k, _)| {
            let kf = fold_umlaut(k);
            kf == id_fold || kf == name_fold
        }) {
            return Some((k.as_str(), v));
        }
    }
    None
}

pub fn capability_for_intent(intent: &str, domain: Option<&str>) -> &'static str {
    match intent {
        "HassGetState" | "HassClimateGetTemperature" => "voice.read_status",
        "KlarGetCalendarEvents" => "voice.calendar_read",
        "KlarCreateCalendarEvent" | "KlarDeleteCalendarEvent" | "KlarMoveCalendarEvent" => "voice.calendar_write",
        "HassStartTimer"
        | "HassCancelTimer"
        | "HassPauseTimer"
        | "HassIncreaseTimer"
        | "HassDecreaseTimer"
        | "HassListAddItem"
        | "HassListCompleteItem"
        | "HassListRemoveItem" => "voice.timers_lists",
        name if name.starts_with("HassMedia") || name.starts_with("Mass") => "voice.media_control",
        _ if matches!(domain, Some("scene" | "script")) => "voice.scripts_scenes",
        _ if matches!(domain, Some("media_player")) => "voice.media_control",
        _ => "voice.control",
    }
}

pub fn speak_rbac_denied(language: &str) -> String {
    let base = language.to_ascii_lowercase();
    let code = base.split(['-', '_']).next().unwrap_or("en");
    match code {
        "de" | "lb" => "Dafür hast du mit deiner Rolle keine Berechtigung.".into(),
        "fr" => "Votre rôle ne dispose pas de cette autorisation.".into(),
        "nl" => "Je rol heeft hier geen toestemming voor.".into(),
        "es" => "Tu rol no tiene permiso para hacer eso.".into(),
        "it" => "Il tuo ruolo non ha il permesso per questa azione.".into(),
        "pt" => "Seu perfil não tem permissão para isso.".into(),
        _ => "Your role doesn't have permission for that.".into(),
    }
}

fn resolve_floor_from_area<'a>(area: Option<&str>, home: &'a HomeGraph) -> Option<&'a str> {
    let raw = area?;
    let folded = fold_umlaut(raw);
    home.areas
        .iter()
        .find(|a| a.area_id.eq_ignore_ascii_case(raw) || fold_umlaut(&a.area_id) == folded || fold_umlaut(&a.name) == folded)
        .and_then(|a| a.floor_id.as_deref())
}

fn lookup_floor<'a>(map: &'a BTreeMap<String, PermEffect>, floor_raw: &str, home: &HomeGraph) -> Option<(&'a String, &'a PermEffect)> {
    let folded = fold_umlaut(floor_raw);
    if let Some(hit) = map.iter().find(|(k, _)| fold_umlaut(k) == folded) {
        return Some(hit);
    }
    if let Some(frec) = home
        .floors
        .iter()
        .find(|f| f.floor_id.eq_ignore_ascii_case(floor_raw) || fold_umlaut(&f.floor_id) == folded || fold_umlaut(&f.name) == folded)
    {
        let fid = fold_umlaut(&frec.floor_id);
        let fname = fold_umlaut(&frec.name);
        if let Some(hit) = map.iter().find(|(k, _)| {
            let kf = fold_umlaut(k);
            kf == fid || kf == fname
        }) {
            return Some(hit);
        }
    }
    None
}

fn prev_weekday(day: &str) -> &'static str {
    match day.to_ascii_lowercase().as_str() {
        "mon" => "sun",
        "tue" => "mon",
        "wed" => "tue",
        "thu" => "wed",
        "fri" => "thu",
        "sat" => "fri",
        "sun" => "sat",
        _ => "mon",
    }
}

fn schedule_allows(schedule: Option<&TimeSchedule>, now_min: u16, weekday: &str) -> bool {
    let Some(sched) = schedule.filter(|s| s.enabled) else {
        return true;
    };
    let day_ok = |d: &str| sched.days.is_empty() || sched.days.iter().any(|x| x.eq_ignore_ascii_case(d));
    let (Some(from), Some(until)) = (parse_hm(&sched.from), parse_hm(&sched.until)) else {
        return day_ok(weekday);
    };
    if from <= until {
        day_ok(weekday) && now_min >= from && now_min <= until
    } else {
        // Overnight window (e.g. 20:00 – 06:00): post-midnight belongs to the previous weekday's schedule!
        (now_min >= from && day_ok(weekday)) || (now_min <= until && day_ok(prev_weekday(weekday)))
    }
}

fn parse_hm(raw: &str) -> Option<u16> {
    let (h, m) = raw.trim().split_once(':')?;
    let hh = h.parse::<u16>().ok()?;
    let mm = m.parse::<u16>().ok()?;
    (hh < 24 && mm < 60).then_some(hh * 60 + mm)
}

fn current_local_clock(time_zone: &str) -> (u16, &'static str) {
    let tz = if time_zone.trim().is_empty() {
        TimeZone::system()
    } else {
        TimeZone::get(time_zone.trim()).unwrap_or_else(|_| TimeZone::system())
    };
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_secs()).ok()).unwrap_or(0);
    let dt = Timestamp::from_second(secs).unwrap_or(Timestamp::UNIX_EPOCH).to_zoned_datetime(tz);
    let day = match dt.date().weekday() {
        Weekday::Monday => "mon",
        Weekday::Tuesday => "tue",
        Weekday::Wednesday => "wed",
        Weekday::Thursday => "thu",
        Weekday::Friday => "fri",
        Weekday::Saturday => "sat",
        Weekday::Sunday => "sun",
    };
    ((dt.time().hour() as u16) * 60 + (dt.time().minute() as u16), day)
}

fn effect_rank(effect: PermEffect) -> u8 {
    match effect {
        PermEffect::Allow => 0,
        PermEffect::Confirm => 1,
        PermEffect::Deny => 2,
    }
}

fn allow_disabled(config: &RbacConfig, speaker_id: Option<&str>) -> RbacDecision {
    let effective_roles = resolve_user_roles(config, speaker_id).into_iter().map(|(_, r)| r).collect();
    RbacDecision {
        effect: PermEffect::Allow,
        allowed: true,
        effective_roles,
        matched_role_id: None,
        matched_role_name: None,
        source: "disabled".into(),
        detail: "RBAC disabled".into(),
    }
}

fn make_decision(
    effect: PermEffect,
    effective_roles: Vec<EffectiveRoleRef>,
    role: &RbacRole,
    source: &'static str,
    detail: String,
) -> RbacDecision {
    RbacDecision {
        effect,
        allowed: effect != PermEffect::Deny,
        effective_roles,
        matched_role_id: Some(role.id.clone()),
        matched_role_name: Some(role.name.clone()),
        source: source.into(),
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::default_home;
    use crate::rbac::types::{RbacGroup, RolePermissions, UserRoleBinding};

    #[test]
    fn default_person_inherits_builtin_user_role_with_full_rights() {
        let cfg = RbacConfig::default();
        let home = default_home();
        let intent = Intent::new("HassTurnOff").with("entity_id", "lock.haustuer").with("domain", "lock");
        let dec = evaluate_intent_at(&cfg, Some("person-lars"), &intent, &home, 12 * 60, "thu");
        assert_eq!(dec.effect, PermEffect::Allow);
        assert!(dec.allowed);
        assert_eq!(dec.effective_roles[0].id, "user");
        assert_eq!(dec.effective_roles[0].via, "default");
    }

    #[test]
    fn custom_child_role_via_group_enforces_domain_area_and_schedule() {
        let mut child_perms = RolePermissions::allow_all();
        child_perms.default_area = PermEffect::Deny;
        child_perms.areas.insert("schlafzimmer".into(), PermEffect::Allow);
        child_perms.domains.insert("lock".into(), PermEffect::Deny);
        child_perms.domains.insert("climate".into(), PermEffect::Confirm);
        child_perms.domains.insert("light".into(), PermEffect::Allow);
        child_perms.schedule = Some(TimeSchedule {
            enabled: true,
            from: "07:00".into(),
            until: "20:00".into(),
            days: vec!["mon".into(), "tue".into(), "wed".into(), "thu".into(), "fri".into()],
        });

        let mut cfg = RbacConfig::default();
        cfg.roles.push(RbacRole {
            id: "kind".into(),
            name: "Kind".into(),
            description: "Kinderzimmer-Rolle".into(),
            color: "#F59E0B".into(),
            icon: "baby".into(),
            builtin: false,
            permissions: child_perms,
        });
        cfg.groups.push(RbacGroup {
            id: "kinder".into(),
            name: "Kinder".into(),
            description: String::new(),
            color: "#F59E0B".into(),
            member_ids: vec!["person-max".into()],
            role_ids: vec!["kind".into()],
        });

        let home = default_home();
        // Light in allowed room during active hours → Allow
        let light_ok = Intent::new("HassTurnOn").with("domain", "light").with("area", "schlafzimmer");
        let dec = evaluate_intent_at(&cfg, Some("person-max"), &light_ok, &home, 14 * 60, "thu");
        assert_eq!(dec.effect, PermEffect::Allow);
        assert_eq!(dec.effective_roles[0].via, "group:Kinder");

        // Light in other room → Deny (default_area)
        let light_other = Intent::new("HassTurnOn").with("domain", "light").with("area", "wohnzimmer");
        let dec = evaluate_intent_at(&cfg, Some("person-max"), &light_other, &home, 14 * 60, "thu");
        assert_eq!(dec.effect, PermEffect::Deny);

        // Climate in allowed room → Confirm
        let climate = Intent::new("HassClimateSetTemperature").with("domain", "climate").with("area", "schlafzimmer");
        let dec = evaluate_intent_at(&cfg, Some("person-max"), &climate, &home, 14 * 60, "thu");
        assert_eq!(dec.effect, PermEffect::Confirm);

        // Lock anywhere → Deny
        let lock = Intent::new("HassTurnOff").with("domain", "lock").with("area", "schlafzimmer");
        let dec = evaluate_intent_at(&cfg, Some("person-max"), &lock, &home, 14 * 60, "thu");
        assert_eq!(dec.effect, PermEffect::Deny);

        // After 20:00 → schedule Deny
        let late = evaluate_intent_at(&cfg, Some("person-max"), &light_ok, &home, 21 * 60 + 30, "thu");
        assert_eq!(late.effect, PermEffect::Deny);
        assert_eq!(late.source, "schedule");

        // Direct group simulation (`group:kinder`) evaluates the group's own assigned roles
        let grp_allow = evaluate_intent_at(&cfg, Some("group:kinder"), &light_ok, &home, 14 * 60, "thu");
        assert_eq!(grp_allow.effect, PermEffect::Allow);
        assert_eq!(grp_allow.effective_roles[0].via, "group:Kinder");

        let grp_confirm = evaluate_intent_at(&cfg, Some("group:kinder"), &climate, &home, 14 * 60, "thu");
        assert_eq!(grp_confirm.effect, PermEffect::Confirm);

        let grp_deny = evaluate_intent_at(&cfg, Some("group:kinder"), &lock, &home, 14 * 60, "thu");
        assert_eq!(grp_deny.effect, PermEffect::Deny);
    }

    #[test]
    fn additive_roles_compose_and_explicit_deny_wins() {
        let mut guest_perms = RolePermissions::allow_all();
        guest_perms.default_domain = PermEffect::Deny;
        guest_perms.domains.insert("light".into(), PermEffect::Allow);

        let mut music_perms = RolePermissions::allow_all();
        music_perms.default_domain = PermEffect::Deny;
        music_perms.domains.insert("media_player".into(), PermEffect::Allow);

        let mut no_front_door = RolePermissions::allow_all();
        no_front_door.entities.insert("lock.front".into(), PermEffect::Deny);

        let mut cfg = RbacConfig::default();
        cfg.roles.push(RbacRole {
            id: "guest".into(),
            name: "Gast".into(),
            description: String::new(),
            color: "#3B82F6".into(),
            icon: "key-round".into(),
            builtin: false,
            permissions: guest_perms,
        });
        cfg.roles.push(RbacRole {
            id: "music".into(),
            name: "Musik".into(),
            description: String::new(),
            color: "#7B61FF".into(),
            icon: "music".into(),
            builtin: false,
            permissions: music_perms,
        });
        cfg.roles.push(RbacRole {
            id: "no-front".into(),
            name: "Keine Haustür".into(),
            description: String::new(),
            color: "#EF4444".into(),
            icon: "lock".into(),
            builtin: false,
            permissions: no_front_door,
        });
        cfg.user_bindings.push(UserRoleBinding { user_id: "u-guest".into(), role_ids: vec!["guest".into(), "music".into()] });
        cfg.user_bindings.push(UserRoleBinding { user_id: "u-mixed".into(), role_ids: vec!["user".into(), "no-front".into()] });

        let home = default_home();
        let light = Intent::new("HassTurnOn").with("domain", "light");
        let media = Intent::new("HassMediaPause").with("domain", "media_player");
        let lock = Intent::new("HassTurnOff").with("entity_id", "lock.front").with("domain", "lock");

        assert_eq!(evaluate_intent_at(&cfg, Some("u-guest"), &light, &home, 12 * 60, "thu").effect, PermEffect::Allow);
        assert_eq!(evaluate_intent_at(&cfg, Some("u-guest"), &media, &home, 12 * 60, "thu").effect, PermEffect::Allow);
        assert_eq!(evaluate_intent_at(&cfg, Some("u-guest"), &lock, &home, 12 * 60, "thu").effect, PermEffect::Deny);

        // User + No-Front-Door: light allowed, lock.front explicitly denied
        assert_eq!(evaluate_intent_at(&cfg, Some("u-mixed"), &light, &home, 12 * 60, "thu").effect, PermEffect::Allow);
        assert_eq!(evaluate_intent_at(&cfg, Some("u-mixed"), &lock, &home, 12 * 60, "thu").effect, PermEffect::Deny);
    }

    #[test]
    fn runtime_nlu_enforces_rbac_deny_confirm_and_default_user_allow() {
        use crate::session::{ActiveSpeaker, Session};
        use crate::types::{ParseDecision, RejectReason, Settings, SpeechBank};

        let home = default_home();
        let settings = Settings::pinned("de");
        let mut restricted = RolePermissions::allow_all();
        restricted.domains.insert("light".into(), PermEffect::Deny);
        let mut confirm_role = RolePermissions::allow_all();
        confirm_role.domains.insert("light".into(), PermEffect::Confirm);

        let mut cfg = RbacConfig::default();
        cfg.roles.push(RbacRole {
            id: "no-light".into(),
            name: "Kein Licht".into(),
            description: String::new(),
            color: "#EF4444".into(),
            icon: "lock".into(),
            builtin: false,
            permissions: restricted,
        });
        cfg.roles.push(RbacRole {
            id: "ask-light".into(),
            name: "Licht bestätigen".into(),
            description: String::new(),
            color: "#F59E0B".into(),
            icon: "shield".into(),
            builtin: false,
            permissions: confirm_role,
        });
        cfg.user_bindings.push(UserRoleBinding { user_id: "u-blocked".into(), role_ids: vec!["no-light".into()] });
        cfg.user_bindings.push(UserRoleBinding { user_id: "u-ask".into(), role_ids: vec!["ask-light".into()] });

        let make_speaker = |id: &str, name: &str| ActiveSpeaker {
            id: Some(id.into()),
            name: name.into(),
            score: Some(0.95),
            satellite_name: "Wohnzimmer".into(),
            person_entity: None,
            calendar: None,
            todo_list: None,
            playlist: None,
        };

        // 1. Default person (no binding → built-in User role) → executes!
        let mut s_default = Session::new();
        s_default.active_speaker = Some(make_speaker("u-normal", "Lars"));
        let out_ok = crate::nlu::parse_with_rbac(
            "Licht im Wohnzimmer an",
            &home,
            &mut s_default,
            &[],
            &settings,
            &[],
            &SpeechBank::default(),
            &[],
            Some(&cfg),
        );
        assert!(matches!(out_ok.decision, ParseDecision::Execute), "got {:?}", out_ok.decision);

        // 2. Denied speaker → Reject::Unsafe with localized refusal & rbac trace!
        let mut s_deny = Session::new();
        s_deny.active_speaker = Some(make_speaker("u-blocked", "Gast"));
        let out_deny = crate::nlu::parse_with_rbac(
            "Licht im Wohnzimmer an",
            &home,
            &mut s_deny,
            &[],
            &settings,
            &[],
            &SpeechBank::default(),
            &[],
            Some(&cfg),
        );
        assert!(matches!(out_deny.decision, ParseDecision::Reject { reason: RejectReason::Unsafe }), "got {:?}", out_deny.decision);
        assert!(out_deny.speech.contains("Berechtigung"), "got {:?}", out_deny.speech);
        assert_eq!(out_deny.policy_trace.as_ref().and_then(|t| t.hit.as_deref()), Some("rbac_deny"));

        // 3. Confirm speaker → ParseDecision::Confirm!
        let mut s_ask = Session::new();
        s_ask.active_speaker = Some(make_speaker("u-ask", "Kind"));
        let out_ask = crate::nlu::parse_with_rbac(
            "Licht im Wohnzimmer an",
            &home,
            &mut s_ask,
            &[],
            &settings,
            &[],
            &SpeechBank::default(),
            &[],
            Some(&cfg),
        );
        assert!(matches!(out_ask.decision, ParseDecision::Confirm { .. }), "got {:?}", out_ask.decision);
    }
}
