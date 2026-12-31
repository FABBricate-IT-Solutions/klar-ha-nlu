//! Role-Based Access Control (RBAC) policy model, catalog, and validation.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const RBAC_SCHEMA_VERSION: u32 = 1;
pub const BUILTIN_USER_ROLE_ID: &str = "user";
pub const UNKNOWN_SPEAKER_ID: &str = "unknown";
pub const MAX_RBAC_ROLES: usize = 64;
pub const MAX_RBAC_GROUPS: usize = 64;
pub const MAX_RBAC_BINDINGS: usize = 256;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermEffect {
    #[default]
    Allow,
    Confirm,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimeSchedule {
    #[serde(default)]
    pub enabled: bool,
    /// Start of allowed window in 24h `"HH:MM"` (inclusive).
    #[serde(default = "default_from")]
    pub from: String,
    /// End of allowed window in 24h `"HH:MM"` (inclusive).
    #[serde(default = "default_until")]
    pub until: String,
    /// Allowed weekdays (`"mon"`, `"tue"`, `"wed"`, `"thu"`, `"fri"`, `"sat"`, `"sun"`). Empty = every day.
    #[serde(default)]
    pub days: Vec<String>,
}

fn default_from() -> String {
    "07:00".into()
}

fn default_until() -> String {
    "22:00".into()
}

impl Default for TimeSchedule {
    fn default() -> Self {
        Self {
            enabled: false,
            from: default_from(),
            until: default_until(),
            days: vec!["mon".into(), "tue".into(), "wed".into(), "thu".into(), "fri".into(), "sat".into(), "sun".into()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RolePermissions {
    /// Platform, voice, AI & administration capabilities (`capability_id -> allowed`).
    pub capabilities: BTreeMap<String, bool>,
    /// Fallback effect for smart-home domains without an explicit override.
    pub default_domain: PermEffect,
    /// Per-domain overrides (`light`, `lock`, `climate`, `cover`, …).
    pub domains: BTreeMap<String, PermEffect>,
    /// Fallback effect for rooms/areas without an explicit override.
    pub default_area: PermEffect,
    /// Per-area overrides (`area_id -> effect`).
    pub areas: BTreeMap<String, PermEffect>,
    /// Per-floor overrides (`floor_id -> effect`).
    pub floors: BTreeMap<String, PermEffect>,
    /// Per-intent overrides (`HassTurnOn`, `HassClimateSetTemperature`, …).
    pub intents: BTreeMap<String, PermEffect>,
    /// Per-entity overrides (`lock.front_door -> deny`).
    pub entities: BTreeMap<String, PermEffect>,
    /// Optional active time window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<TimeSchedule>,
}

impl Default for RolePermissions {
    fn default() -> Self {
        Self::allow_all()
    }
}

impl RolePermissions {
    pub fn allow_all() -> Self {
        let mut capabilities = BTreeMap::new();
        for cap in CAPABILITY_CATALOG {
            capabilities.insert(cap.id.to_string(), true);
        }
        Self {
            capabilities,
            default_domain: PermEffect::Allow,
            domains: BTreeMap::new(),
            default_area: PermEffect::Allow,
            areas: BTreeMap::new(),
            floors: BTreeMap::new(),
            intents: BTreeMap::new(),
            entities: BTreeMap::new(),
            schedule: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RbacRole {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_role_color")]
    pub color: String,
    #[serde(default = "default_role_icon")]
    pub icon: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub permissions: RolePermissions,
}

fn default_role_color() -> String {
    "#4F8A6E".into()
}

fn default_role_icon() -> String {
    "shield".into()
}

impl RbacRole {
    pub fn builtin_user() -> Self {
        Self {
            id: BUILTIN_USER_ROLE_ID.into(),
            name: "User".into(),
            description: "Standardrolle für jede Person — standardmäßig volle Berechtigungen für alle Bereiche.".into(),
            color: "#4F8A6E".into(),
            icon: "user-check".into(),
            builtin: true,
            permissions: RolePermissions::allow_all(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RbacGroup {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_group_color")]
    pub color: String,
    #[serde(default)]
    pub member_ids: Vec<String>,
    #[serde(default)]
    pub role_ids: Vec<String>,
}

fn default_group_color() -> String {
    "#3B82F6".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserRoleBinding {
    pub user_id: String,
    #[serde(default)]
    pub role_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RbacConfig {
    pub schema_version: u32,
    pub enabled: bool,
    pub default_role_id: String,
    pub unknown_speaker_role_id: String,
    pub roles: Vec<RbacRole>,
    pub groups: Vec<RbacGroup>,
    pub user_bindings: Vec<UserRoleBinding>,
}

impl Default for RbacConfig {
    fn default() -> Self {
        Self {
            schema_version: RBAC_SCHEMA_VERSION,
            enabled: true,
            default_role_id: BUILTIN_USER_ROLE_ID.into(),
            unknown_speaker_role_id: BUILTIN_USER_ROLE_ID.into(),
            roles: vec![RbacRole::builtin_user()],
            groups: Vec::new(),
            user_bindings: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CapabilitySpec {
    pub id: &'static str,
    pub group: &'static str,
    pub label_de: &'static str,
    pub label_en: &'static str,
    pub desc_de: &'static str,
    pub desc_en: &'static str,
}

pub const CAPABILITY_CATALOG: &[CapabilitySpec] = &[
    // Voice & Home Control
    CapabilitySpec {
        id: "voice.control",
        group: "voice",
        label_de: "Sprachsteuerung nutzen",
        label_en: "Use voice control",
        desc_de: "Darf Geräte per Sprache oder Assist steuern.",
        desc_en: "Control smart-home devices via voice or Assist.",
    },
    CapabilitySpec {
        id: "voice.read_status",
        group: "voice",
        label_de: "Status & Sensoren abfragen",
        label_en: "Query status & sensors",
        desc_de: "Temperaturen, offene Fenster, Wetter und Gerätezustände abfragen.",
        desc_en: "Ask for temperatures, open windows, weather, and device states.",
    },
    CapabilitySpec {
        id: "voice.area_wide",
        group: "voice",
        label_de: "Raum- & Etagenbefehle",
        label_en: "Room & floor-wide commands",
        desc_de: "Mehrere Geräte gleichzeitig schalten (z. B. Alle Lichter aus, Alle Rollos zu).",
        desc_en: "Control multiple devices at once (e.g. All lights off, Close all blinds).",
    },
    CapabilitySpec {
        id: "voice.scripts_scenes",
        group: "voice",
        label_de: "Szenen, Skripte & Routinen",
        label_en: "Scenes, scripts & routines",
        desc_de: "Home-Assistant-Szenen, Skripte und Sprachroutinen auslösen.",
        desc_en: "Trigger Home Assistant scenes, scripts, and voice routines.",
    },
    CapabilitySpec {
        id: "voice.media_control",
        group: "voice",
        label_de: "Medien & Lautstärke",
        label_en: "Media & volume control",
        desc_de: "Musik, Fernseher, Playlisten und Lautstärke steuern.",
        desc_en: "Control music, TVs, playlists, and speaker volume.",
    },
    CapabilitySpec {
        id: "voice.timers_lists",
        group: "voice",
        label_de: "Timer, Erinnerungen & Listen",
        label_en: "Timers, reminders & lists",
        desc_de: "Timer starten/stoppen sowie Einkaufs- und Aufgabenlisten bearbeiten.",
        desc_en: "Start/stop timers and manage shopping or to-do lists.",
    },
    CapabilitySpec {
        id: "voice.calendar_read",
        group: "voice",
        label_de: "Kalender abfragen",
        label_en: "Read calendar",
        desc_de: "Termine für heute, morgen oder die Woche vorlesen lassen.",
        desc_en: "Ask for today’s, tomorrow’s, or weekly calendar events.",
    },
    CapabilitySpec {
        id: "voice.calendar_write",
        group: "voice",
        label_de: "Termine erstellen & ändern",
        label_en: "Create & edit calendar events",
        desc_de: "Kalendereinträge anlegen, verschieben oder löschen.",
        desc_en: "Create, move, or delete calendar entries.",
    },
    // AI & Knowledge
    CapabilitySpec {
        id: "ai.chat",
        group: "ai",
        label_de: "KI-Chat & Fallback-LLM",
        label_en: "AI chat & fallback LLM",
        desc_de: "Freie Fragen und Gespräche über das konfigurierte LLM führen.",
        desc_en: "Ask general questions and chat through the configured LLM.",
    },
    CapabilitySpec {
        id: "ai.web_lookup",
        group: "ai",
        label_de: "Websuche & Nachrichten",
        label_en: "Web lookup & news",
        desc_de: "Wikipedia-Abfragen und Nachrichten-Briefings abrufen.",
        desc_en: "Fetch Wikipedia lookups and news briefings.",
    },
    CapabilitySpec {
        id: "ai.llm_tools",
        group: "ai",
        label_de: "KI-Werkzeuge (Home-Tools)",
        label_en: "AI home tools",
        desc_de: "Dem LLM erlauben, direkt Aktionen über Klar-Werkzeuge auszuführen.",
        desc_en: "Allow the LLM to invoke smart-home actions via Klar tools.",
    },
    CapabilitySpec {
        id: "ai.lotse",
        group: "ai",
        label_de: "Lotse-Assistent (UI)",
        label_en: "Lotse assistant (UI)",
        desc_de: "Den integrierten KI-Trainer & Konfigurations-Lotsen verwenden.",
        desc_en: "Use the built-in AI trainer and configuration assistant.",
    },
    // Administration & Settings
    CapabilitySpec {
        id: "admin.settings",
        group: "admin",
        label_de: "Engine & Einstellungen",
        label_en: "Engine & settings",
        desc_de: "Sprachen, Persönlichkeit, LLM-Endpunkt und Engine-Optionen ändern.",
        desc_en: "Modify languages, personality, LLM endpoint, and engine options.",
    },
    CapabilitySpec {
        id: "admin.rules",
        group: "admin",
        label_de: "Regeln, Sätze & Antworten",
        label_en: "Rules, phrases & replies",
        desc_de: "Hausregeln, Routinen, eigene Sätze und Antwort-Schemas bearbeiten.",
        desc_en: "Edit house policies, routines, custom phrases, and reply templates.",
    },
    CapabilitySpec {
        id: "admin.house",
        group: "admin",
        label_de: "Haus, Räume & Geräte",
        label_en: "House, rooms & devices",
        desc_de: "Geräte-Zuordnungen, Aliase, Raum-Graph und Kalibrierung ändern.",
        desc_en: "Edit device mappings, aliases, room graph, and calibration.",
    },
    CapabilitySpec {
        id: "admin.voice_profiles",
        group: "admin",
        label_de: "Klar Voice & Stimmprofile",
        label_en: "Klar Voice & voiceprints",
        desc_de: "Personen, Stimmproben, Satelliten und ONNX-Modelle verwalten.",
        desc_en: "Manage people, voice samples, satellites, and ONNX models.",
    },
    CapabilitySpec {
        id: "admin.conversations",
        group: "admin",
        label_de: "Gespräche & Audio-Verlauf",
        label_en: "Conversations & audio log",
        desc_de: "Gesprächs-Journal und Audio-Aufnahmen ansehen oder löschen.",
        desc_en: "View or delete conversation journal entries and audio recordings.",
    },
    CapabilitySpec {
        id: "admin.rbac",
        group: "admin",
        label_de: "Rollen, Gruppen & Zugriff",
        label_en: "Roles, groups & access",
        desc_de: "RBAC-Rollen, Gruppen und Berechtigungszuweisungen verwalten.",
        desc_en: "Manage RBAC roles, groups, and user role assignments.",
    },
    CapabilitySpec {
        id: "admin.backup",
        group: "admin",
        label_de: "Backup & Wiederherstellung",
        label_en: "Backup & restore",
        desc_de: "Konfigurations-Backups herunterladen und wiederherstellen.",
        desc_en: "Export and restore configuration backup archives.",
    },
];

pub const STANDARD_DOMAINS: &[&str] = &[
    "light",
    "switch",
    "climate",
    "cover",
    "lock",
    "media_player",
    "fan",
    "vacuum",
    "scene",
    "script",
    "alarm_control_panel",
    "sensor",
    "binary_sensor",
    "weather",
    "camera",
    "button",
    "calendar",
    "todo",
    "timer",
];

const VALID_DAYS: &[&str] = &["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

pub fn sanitize_rbac_config(mut cfg: RbacConfig) -> Result<RbacConfig, &'static str> {
    cfg.schema_version = RBAC_SCHEMA_VERSION;
    if cfg.roles.len() > MAX_RBAC_ROLES {
        return Err("too many roles");
    }
    if cfg.groups.len() > MAX_RBAC_GROUPS {
        return Err("too many groups");
    }
    if cfg.user_bindings.len() > MAX_RBAC_BINDINGS {
        return Err("too many user bindings");
    }

    let mut seen_roles = BTreeSet::new();
    for role in &mut cfg.roles {
        role.id = role.id.trim().to_ascii_lowercase();
        if !valid_slug(&role.id) {
            return Err("invalid role id");
        }
        if !seen_roles.insert(role.id.clone()) {
            return Err("duplicate role id");
        }
        role.name = role.name.trim().to_string();
        if role.name.is_empty() || role.name.chars().count() > 64 {
            return Err("role name must be 1–64 characters");
        }
        if role.description.chars().count() > 240 {
            return Err("role description too long");
        }
        if !valid_hex(&role.color) {
            role.color = default_role_color();
        }
        if role.icon.trim().is_empty() || role.icon.len() > 32 {
            role.icon = default_role_icon();
        }
        role.builtin = role.id == BUILTIN_USER_ROLE_ID;
        sanitize_permissions(&mut role.permissions)?;
    }

    if !seen_roles.contains(BUILTIN_USER_ROLE_ID) {
        cfg.roles.insert(0, RbacRole::builtin_user());
        seen_roles.insert(BUILTIN_USER_ROLE_ID.into());
    }

    if !seen_roles.contains(&cfg.default_role_id) {
        cfg.default_role_id = BUILTIN_USER_ROLE_ID.into();
    }
    if !seen_roles.contains(&cfg.unknown_speaker_role_id) {
        cfg.unknown_speaker_role_id = BUILTIN_USER_ROLE_ID.into();
    }

    let mut seen_groups = BTreeSet::new();
    for group in &mut cfg.groups {
        group.id = group.id.trim().to_ascii_lowercase();
        if !valid_slug(&group.id) {
            return Err("invalid group id");
        }
        if !seen_groups.insert(group.id.clone()) {
            return Err("duplicate group id");
        }
        group.name = group.name.trim().to_string();
        if group.name.is_empty() || group.name.chars().count() > 64 {
            return Err("group name must be 1–64 characters");
        }
        if group.description.chars().count() > 240 {
            return Err("group description too long");
        }
        if !valid_hex(&group.color) {
            group.color = default_group_color();
        }
        group.member_ids = dedup_clean(&group.member_ids, 64);
        group.role_ids = dedup_clean(&group.role_ids, 64).into_iter().filter(|rid| seen_roles.contains(rid)).collect();
    }

    let mut seen_users = BTreeSet::new();
    let mut clean_bindings = Vec::with_capacity(cfg.user_bindings.len());
    for mut binding in cfg.user_bindings {
        binding.user_id = binding.user_id.trim().to_string();
        if binding.user_id.is_empty() || binding.user_id.len() > 64 || !seen_users.insert(binding.user_id.clone()) {
            continue;
        }
        binding.role_ids = dedup_clean(&binding.role_ids, 64).into_iter().filter(|rid| seen_roles.contains(rid)).collect();
        clean_bindings.push(binding);
    }
    cfg.user_bindings = clean_bindings;

    Ok(cfg)
}

fn sanitize_permissions(perms: &mut RolePermissions) -> Result<(), &'static str> {
    let known_caps: BTreeSet<&str> = CAPABILITY_CATALOG.iter().map(|c| c.id).collect();
    perms.capabilities.retain(|k, _| known_caps.contains(k.as_str()));
    for cap in CAPABILITY_CATALOG {
        perms.capabilities.entry(cap.id.to_string()).or_insert(true);
    }
    clean_map(&mut perms.domains, 64);
    clean_map(&mut perms.areas, 128);
    clean_map(&mut perms.floors, 128);
    clean_map(&mut perms.intents, 64);
    clean_map(&mut perms.entities, 128);
    if let Some(sched) = &mut perms.schedule {
        if !valid_hhmm(&sched.from) || !valid_hhmm(&sched.until) {
            return Err("invalid schedule time (expected HH:MM)");
        }
        sched.days = sched.days.iter().map(|d| d.trim().to_ascii_lowercase()).filter(|d| VALID_DAYS.contains(&d.as_str())).collect();
    }
    Ok(())
}

fn clean_map(map: &mut BTreeMap<String, PermEffect>, max_key_len: usize) {
    let entries: Vec<(String, PermEffect)> = map
        .iter()
        .filter_map(|(k, v)| {
            let clean = k.trim();
            (!clean.is_empty() && clean.len() <= max_key_len && !clean.chars().any(char::is_control)).then(|| (clean.to_string(), *v))
        })
        .take(256)
        .collect();
    *map = entries.into_iter().collect();
}

fn dedup_clean(items: &[String], max_len: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in items {
        let clean = raw.trim();
        if !clean.is_empty() && clean.len() <= max_len && seen.insert(clean.to_string()) {
            out.push(clean.to_string());
        }
    }
    out
}

fn valid_slug(s: &str) -> bool {
    !s.is_empty() && s.len() <= 48 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn valid_hex(s: &str) -> bool {
    let t = s.trim();
    t.strip_prefix('#').is_some_and(|hex| matches!(hex.len(), 3 | 6) && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn valid_hhmm(s: &str) -> bool {
    let Some((h, m)) = s.trim().split_once(':') else {
        return false;
    };
    if h.len() != 2 || m.len() != 2 {
        return false;
    }
    matches!((h.parse::<u8>(), m.parse::<u8>()), (Ok(hh), Ok(mm)) if hh < 24 && mm < 60)
}
