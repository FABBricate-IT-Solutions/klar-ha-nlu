//! Klar Tool Guard: authorizes and audits LLM tool calls on chat hits through Klar's
//! RBAC policy engine, house policies, and risky-action confirmation guard.

use crate::rbac::{capability_for_intent, evaluate_target, EvalQuery, PermEffect, RbacConfig};
use crate::types::{HomeGraph, PolicyEffect, PolicyRule, Settings};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Instant;

#[derive(Debug, Clone, Deserialize)]
pub struct ToolGuardRequest {
    pub tool_name: String,
    #[serde(default)]
    pub arguments: Value,
    #[serde(default)]
    pub speaker_id: Option<String>,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub preferred_area: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolGuardVerdict {
    Allow,
    Confirm,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolGuardOutcome {
    pub tool_name: String,
    pub verdict: ToolGuardVerdict,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speech: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    pub latency_ms: u64,
}

/// Compact trace attached to a `ConversationTurn` so the Conversations UI displays every guarded tool call.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TurnToolTrace {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub verdict: ToolGuardVerdict,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}

/// Evaluate a proposed LLM tool call against Klar's RBAC, Policies, and Risky-Action Guard.
pub fn evaluate_tool_call(
    req: &ToolGuardRequest,
    rbac: &RbacConfig,
    policies: &[PolicyRule],
    home: &HomeGraph,
    settings: &Settings,
) -> ToolGuardOutcome {
    let started = Instant::now();
    let tool = req.tool_name.trim();
    let lang = req.language.as_deref().unwrap_or(&settings.default_language);
    let de = lang.to_ascii_lowercase().starts_with("de");
    let finish = |verdict: ToolGuardVerdict,
                  reason: String,
                  speech: Option<String>,
                  target: Option<String>,
                  domain: Option<String>,
                  area: Option<String>| ToolGuardOutcome {
        tool_name: tool.to_string(),
        verdict,
        reason,
        speech,
        target,
        domain,
        area,
        latency_ms: started.elapsed().as_millis() as u64,
    };

    if tool.is_empty() || tool.len() > 128 || tool.chars().any(char::is_control) {
        return finish(
            ToolGuardVerdict::Deny,
            "invalid_tool_name".into(),
            Some(if de { "Ungültiger Werkzeugaufruf blockiert." } else { "Invalid tool call blocked." }.into()),
            None,
            None,
            None,
        );
    }

    let args = parse_args_object(&req.arguments);
    let canonical_tool = tool.rsplit_once("__").map(|(_, name)| name).unwrap_or(tool);
    let lower = canonical_tool.to_ascii_lowercase();

    // 1. Built-in Klar read-only knowledge/news/time/live-context tools.
    if is_safe_read_tool(&lower) {
        let query_str = arg_str(&args, &["query", "topic", "name", "area"]);
        // Still respect explicit RBAC denial of `voice.read_status` when RBAC is enabled!
        if rbac.enabled && matches!(lower.as_str(), "getlivecontext" | "hassgetstate") {
            let area = arg_str(&args, &["area"]).or_else(|| req.preferred_area.clone());
            let domain = arg_str(&args, &["domain"]).map(|d| d.to_ascii_lowercase());
            let q = EvalQuery {
                user_id: req.speaker_id.as_deref(),
                intent: Some(canonical_tool),
                domain: domain.as_deref(),
                area: area.as_deref(),
                floor: None,
                entity_id: None,
                capability: Some("voice.read_status"),
                area_wide: false,
            };
            let decision = evaluate_target(rbac, &q, home, &settings.time_zone);
            if !decision.allowed {
                return finish(
                    ToolGuardVerdict::Deny,
                    format!("rbac:{}", decision.detail),
                    Some(deny_speech(de, &decision.detail)),
                    query_str,
                    domain,
                    area,
                );
            }
        }
        return finish(ToolGuardVerdict::Allow, "read_only_tool".into(), None, query_str, None, None);
    }

    // 2. Hard-deny arbitrary unrestricted service calls unless explicitly allowed by policy.
    if lower == "hasscallservice" || lower.contains("shell_command") || lower.contains("rest_command") || lower.contains("hassio") {
        return finish(
            ToolGuardVerdict::Deny,
            "unsafe_arbitrary_service".into(),
            Some(
                if de {
                    "Direkte System- oder Service-Aufrufe sind über Chat-Tools durch Klar gesperrt."
                } else {
                    "Direct system or arbitrary service calls are blocked by Klar's tool guard."
                }
                .into(),
            ),
            arg_str(&args, &["service", "domain", "entity_id"]),
            arg_str(&args, &["domain"]),
            None,
        );
    }

    // 3. Resolve target entity / domain / area / floor from HomeGraph + tool arguments.
    let resolved = resolve_tool_target(canonical_tool, &args, req.preferred_area.as_deref(), home);
    let area_wide = resolved.capability != "voice.read_status"
        && resolved.entity_id.is_none()
        && (resolved.area.is_some() || resolved.floor.is_some())
        && arg_str(&args, &["name"]).is_none();

    // 4. Evaluate Klar RBAC for the detected speaker.
    let eval_q = EvalQuery {
        user_id: req.speaker_id.as_deref(),
        intent: Some(canonical_tool),
        domain: resolved.domain.as_deref(),
        area: resolved.area.as_deref(),
        floor: resolved.floor.as_deref(),
        entity_id: resolved.entity_id.as_deref(),
        capability: Some(resolved.capability),
        area_wide,
    };
    let rbac_decision = evaluate_target(rbac, &eval_q, home, &settings.time_zone);
    match rbac_decision.effect {
        PermEffect::Deny => {
            return finish(
                ToolGuardVerdict::Deny,
                format!("rbac:{}", rbac_decision.detail),
                Some(deny_speech(de, &rbac_decision.detail)),
                resolved.display_target(),
                resolved.domain,
                resolved.area,
            );
        }
        PermEffect::Confirm => {
            return finish(
                ToolGuardVerdict::Confirm,
                format!("rbac_confirm:{}", rbac_decision.detail),
                Some(confirm_speech(de, resolved.display_target().as_deref().unwrap_or(canonical_tool))),
                resolved.display_target(),
                resolved.domain,
                resolved.area,
            );
        }
        PermEffect::Allow => {}
    }

    // 5. Evaluate explicit Klar house policy rules (`block` / `confirm`).
    if let Some((effect, rule_id)) = matching_house_policy(policies, canonical_tool, &resolved, area_wide) {
        match effect {
            PolicyEffect::Block => {
                return finish(
                    ToolGuardVerdict::Deny,
                    format!("policy_block:{rule_id}"),
                    Some(
                        if de {
                            "Diese Aktion ist durch eine Klar-Richtlinie gesperrt."
                        } else {
                            "This action is blocked by a Klar policy rule."
                        }
                        .into(),
                    ),
                    resolved.display_target(),
                    resolved.domain,
                    resolved.area,
                );
            }
            PolicyEffect::Confirm => {
                return finish(
                    ToolGuardVerdict::Confirm,
                    format!("policy_confirm:{rule_id}"),
                    Some(confirm_speech(de, resolved.display_target().as_deref().unwrap_or(tool))),
                    resolved.display_target(),
                    resolved.domain,
                    resolved.area,
                );
            }
            _ => {}
        }
    }

    // 6. Risky-action guard (locks, alarms, security covers, garage doors) when `confirm_risky_actions` is enabled.
    if settings.confirm_risky_actions && is_risky_tool(&lower, resolved.domain.as_deref(), resolved.entity_id.as_deref(), &args) {
        return finish(
            ToolGuardVerdict::Confirm,
            "risky_action_confirm".into(),
            Some(confirm_speech(de, resolved.display_target().as_deref().unwrap_or(tool))),
            resolved.display_target(),
            resolved.domain,
            resolved.area,
        );
    }

    finish(ToolGuardVerdict::Allow, "klar_guard_allow".into(), None, resolved.display_target(), resolved.domain, resolved.area)
}

#[derive(Debug, Default)]
struct ResolvedTarget {
    entity_id: Option<String>,
    entity_name: Option<String>,
    domain: Option<String>,
    area: Option<String>,
    floor: Option<String>,
    capability: &'static str,
}

impl ResolvedTarget {
    fn display_target(&self) -> Option<String> {
        self.entity_name
            .clone()
            .or_else(|| self.entity_id.clone())
            .or_else(|| self.area.clone())
            .or_else(|| self.floor.clone())
            .or_else(|| self.domain.clone())
    }
}

fn resolve_tool_target(
    tool: &str,
    args: &serde_json::Map<String, Value>,
    preferred_area: Option<&str>,
    home: &HomeGraph,
) -> ResolvedTarget {
    let lower = tool.to_ascii_lowercase();
    let mut entity_id = arg_str(args, &["entity_id", "target"]);
    let raw_name = arg_str(args, &["name", "device", "entity"]);
    let mut area = arg_str(args, &["area", "area_name", "room"]);
    let floor = arg_str(args, &["floor", "floor_name"]);
    let mut domain = arg_str(args, &["domain"]).map(|d| d.to_ascii_lowercase());
    let mut entity_name = raw_name.clone();

    if entity_id.is_none() {
        if let Some(name) = raw_name.as_deref() {
            let nl = name.to_ascii_lowercase();
            let area_l = area.as_deref().map(str::to_ascii_lowercase);
            if let Some(ent) = home.entities.iter().find(|e| {
                let name_hit = e.name.to_ascii_lowercase() == nl
                    || e.entity_id.eq_ignore_ascii_case(name)
                    || e.aliases.iter().any(|a| a.to_ascii_lowercase() == nl);
                let area_ok = area_l.as_ref().is_none_or(|al| e.area.as_deref().is_some_and(|ea| ea.to_ascii_lowercase() == *al));
                name_hit && area_ok
            }) {
                entity_id = Some(ent.entity_id.clone());
                entity_name = Some(ent.name.clone());
                if domain.is_none() {
                    domain = Some(ent.domain.clone());
                }
                if area.is_none() {
                    area = ent.area.clone();
                }
            }
        }
    } else if let Some(eid) = entity_id.as_deref() {
        if let Some(ent) = home.entities.iter().find(|e| e.entity_id.eq_ignore_ascii_case(eid)) {
            entity_name = Some(ent.name.clone());
            if domain.is_none() {
                domain = Some(ent.domain.clone());
            }
            if area.is_none() {
                area = ent.area.clone();
            }
        } else if domain.is_none() {
            domain = eid.split('.').next().map(|s| s.to_ascii_lowercase());
        }
    }

    if domain.is_none() {
        domain = infer_domain_from_tool(&lower);
    }
    if area.is_none() && floor.is_none() && entity_id.is_none() {
        area = preferred_area.map(str::to_string);
    }
    let capability = capability_for_intent(tool, domain.as_deref());
    ResolvedTarget { entity_id, entity_name, domain, area, floor, capability }
}

fn infer_domain_from_tool(lower: &str) -> Option<String> {
    if lower.contains("light") {
        Some("light".into())
    } else if lower.contains("climate") || lower.contains("temperature") {
        Some("climate".into())
    } else if lower.contains("lock") {
        Some("lock".into())
    } else if lower.contains("cover") || lower.contains("position") {
        Some("cover".into())
    } else if lower.contains("media") || lower.contains("volume") {
        Some("media_player".into())
    } else if lower.contains("vacuum") {
        Some("vacuum".into())
    } else if lower.contains("fan") {
        Some("fan".into())
    } else if lower.contains("script") {
        Some("script".into())
    } else if lower.contains("scene") {
        Some("scene".into())
    } else if lower.contains("todo") || lower.contains("shoppinglist") {
        Some("todo".into())
    } else if lower.contains("calendar") {
        Some("calendar".into())
    } else {
        None
    }
}

fn is_safe_read_tool(lower: &str) -> bool {
    matches!(
        lower,
        "klar.lookup"
            | "klar.news"
            | "getlivecontext"
            | "getdatetime"
            | "hassgetstate"
            | "hassgetcurrenttime"
            | "hassgetcurrentdate"
            | "klargetcalendarevents"
            | "klargettodoitems"
            | "klargetweather"
    )
}

fn is_risky_tool(lower: &str, domain: Option<&str>, entity_id: Option<&str>, args: &serde_json::Map<String, Value>) -> bool {
    if lower.contains("unlock")
        || lower.contains("disarm")
        || lower.contains("alarm")
        || lower.contains("_arm")
        || lower.ends_with("arm")
        || lower.contains("delete")
        || lower.contains("reboot")
        || lower.contains("restart")
    {
        return true;
    }
    if matches!(domain, Some("lock" | "alarm_control_panel" | "siren")) {
        return true;
    }
    let hay = format!(
        "{} {} {}",
        entity_id.unwrap_or(""),
        arg_str(args, &["name"]).unwrap_or_default(),
        arg_str(args, &["area"]).unwrap_or_default()
    )
    .to_ascii_lowercase();
    (lower.contains("open") || domain == Some("cover"))
        && (hay.contains("garage")
            || hay.contains("tor")
            || hay.contains("gate")
            || hay.contains("tür")
            || hay.contains("tuer")
            || hay.contains("door"))
}

fn matching_house_policy<'a>(
    policies: &'a [PolicyRule],
    tool: &str,
    target: &ResolvedTarget,
    area_wide: bool,
) -> Option<(PolicyEffect, &'a str)> {
    for rule in policies {
        if !rule.enabled || !matches!(rule.effect, PolicyEffect::Block | PolicyEffect::Confirm) {
            continue;
        }
        let w = &rule.when;
        // Skip phrase-scoped rules when evaluating structured tool calls so they never over-block unrelated targets.
        if w.phrase.is_some() {
            continue;
        }
        let has_any = w.intent.is_some()
            || w.domain.is_some()
            || w.area.is_some()
            || w.entity_id.is_some()
            || w.floor.is_some()
            || w.name.is_some()
            || w.area_wide;
        if !has_any {
            continue;
        }
        if let Some(ref i) = w.intent {
            if !i.eq_ignore_ascii_case(tool) {
                continue;
            }
        }
        if let Some(ref d) = w.domain {
            if !target.domain.as_deref().is_some_and(|td| td.eq_ignore_ascii_case(d)) {
                continue;
            }
        }
        if let Some(ref a) = w.area {
            if !target.area.as_deref().is_some_and(|ta| ta.eq_ignore_ascii_case(a)) {
                continue;
            }
        }
        if let Some(ref e) = w.entity_id {
            if !target.entity_id.as_deref().is_some_and(|te| te.eq_ignore_ascii_case(e)) {
                continue;
            }
        }
        if let Some(ref f) = w.floor {
            if !target.floor.as_deref().is_some_and(|tf| tf.eq_ignore_ascii_case(f)) {
                continue;
            }
        }
        if let Some(ref n) = w.name {
            if !target.entity_name.as_deref().is_some_and(|tn| tn.eq_ignore_ascii_case(n)) {
                continue;
            }
        }
        if w.area_wide && !area_wide {
            continue;
        }
        return Some((rule.effect, rule.id.as_str()));
    }
    None
}

fn parse_args_object(val: &Value) -> serde_json::Map<String, Value> {
    match val {
        Value::Object(m) => m.clone(),
        Value::String(s) => serde_json::from_str::<Value>(s).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default(),
        _ => serde_json::Map::new(),
    }
}

fn arg_str(args: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &k in keys {
        if let Some(v) = args.get(k) {
            if let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                return Some(s.to_string());
            }
            if let Some(arr) = v.as_array() {
                if let Some(first) = arr.first().and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    return Some(first.to_string());
                }
            }
        }
    }
    None
}

fn deny_speech(de: bool, reason: &str) -> String {
    if de {
        format!("Klar hat diese Aktion aus Sicherheits- oder Rechtegründen blockiert ({reason}).")
    } else {
        format!("Klar blocked this action due to access or safety policy ({reason}).")
    }
}

fn confirm_speech(de: bool, target: &str) -> String {
    if de {
        format!("Sicherheitsprüfung durch Klar: Soll „{target}“ wirklich ausgeführt werden? Bitte kurz bestätigen.")
    } else {
        format!("Klar safety guard: should \"{target}\" really be executed? Please confirm first.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::default_home;
    use crate::rbac::{PermEffect, RbacConfig, RbacRole, RolePermissions, UserRoleBinding};

    #[test]
    fn allows_safe_lookup_and_blocks_arbitrary_service_calls() {
        let home = default_home();
        let settings = Settings::pinned("de");
        let rbac = RbacConfig::default();

        let lookup = evaluate_tool_call(
            &ToolGuardRequest {
                tool_name: "klar.lookup".into(),
                arguments: serde_json::json!({ "query": "Höhe Zugspitze" }),
                speaker_id: Some("lars".into()),
                conversation_id: None,
                language: Some("de".into()),
                preferred_area: None,
            },
            &rbac,
            &[],
            &home,
            &settings,
        );
        assert_eq!(lookup.verdict, ToolGuardVerdict::Allow);

        let svc = evaluate_tool_call(
            &ToolGuardRequest {
                tool_name: "HassCallService".into(),
                arguments: serde_json::json!({ "domain": "homeassistant", "service": "restart" }),
                speaker_id: Some("lars".into()),
                conversation_id: None,
                language: Some("de".into()),
                preferred_area: None,
            },
            &rbac,
            &[],
            &home,
            &settings,
        );
        assert_eq!(svc.verdict, ToolGuardVerdict::Deny);
    }

    #[test]
    fn requires_confirmation_for_risky_locks_and_enforces_rbac_denial() {
        let home = default_home();
        let mut settings = Settings::pinned("de");
        settings.confirm_risky_actions = true;
        let rbac = RbacConfig::default();

        let unlock = evaluate_tool_call(
            &ToolGuardRequest {
                tool_name: "HassUnlock".into(),
                arguments: serde_json::json!({ "name": "Haustür" }),
                speaker_id: Some("lars".into()),
                conversation_id: None,
                language: Some("de".into()),
                preferred_area: None,
            },
            &rbac,
            &[],
            &home,
            &settings,
        );
        assert_eq!(unlock.verdict, ToolGuardVerdict::Confirm);

        let mut strict_rbac = RbacConfig { enabled: true, ..RbacConfig::default() };
        let mut perms = RolePermissions::allow_all();
        perms.domains.insert("light".into(), PermEffect::Deny);
        strict_rbac.roles.push(RbacRole {
            id: "guest".into(),
            name: "Guest".into(),
            description: String::new(),
            color: "#64748b".into(),
            icon: "shield".into(),
            builtin: false,
            permissions: perms,
        });
        strict_rbac.user_bindings.push(UserRoleBinding { user_id: "guest_1".into(), role_ids: vec!["guest".into()] });
        let denied = evaluate_tool_call(
            &ToolGuardRequest {
                tool_name: "HassTurnOn".into(),
                arguments: serde_json::json!({ "domain": "light", "area": "Wohnzimmer" }),
                speaker_id: Some("guest_1".into()),
                conversation_id: None,
                language: Some("de".into()),
                preferred_area: None,
            },
            &strict_rbac,
            &[],
            &home,
            &settings,
        );
        assert_eq!(denied.verdict, ToolGuardVerdict::Deny);
        assert!(denied.reason.starts_with("rbac:"));
    }
}
