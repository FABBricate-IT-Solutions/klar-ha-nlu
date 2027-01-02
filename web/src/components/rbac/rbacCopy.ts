import {
  BabyIcon,
  CrownIcon,
  EyeIcon,
  HomeIcon,
  KeyRoundIcon,
  LockIcon,
  MusicIcon,
  ShieldIcon,
  SparklesIcon,
  UserCheckIcon,
} from "lucide-react";
import type { CapabilitySpec, PermEffect, RbacRole, RolePermissions } from "./rbacTypes";

export const RBAC_PALETTE = [
  "#4F8A6E",
  "#3B82F6",
  "#7B61FF",
  "#D98A2B",
  "#14B8A6",
  "#EC4899",
  "#EF4444",
  "#64748B",
] as const;

export const ROLE_ICONS = [
  { id: "user-check", Icon: UserCheckIcon, labelDe: "Benutzer", labelEn: "User" },
  { id: "shield", Icon: ShieldIcon, labelDe: "Schild", labelEn: "Shield" },
  { id: "crown", Icon: CrownIcon, labelDe: "Admin", labelEn: "Crown" },
  { id: "baby", Icon: BabyIcon, labelDe: "Kind", labelEn: "Child" },
  { id: "key-round", Icon: KeyRoundIcon, labelDe: "Gast", labelEn: "Guest" },
  { id: "eye", Icon: EyeIcon, labelDe: "Lesend", labelEn: "Read-only" },
  { id: "lock", Icon: LockIcon, labelDe: "Schutz", labelEn: "Lock" },
  { id: "home", Icon: HomeIcon, labelDe: "Zuhause", labelEn: "Home" },
  { id: "music", Icon: MusicIcon, labelDe: "Medien", labelEn: "Media" },
  { id: "sparkles", Icon: SparklesIcon, labelDe: "KI", labelEn: "AI" },
] as const;

export function roleIconComponent(iconId: string) {
  return ROLE_ICONS.find((item) => item.id === iconId)?.Icon ?? ShieldIcon;
}

const DOMAIN_LABELS_DE: Record<string, string> = {
  light: "Lichter",
  switch: "Schalter & Stecker",
  climate: "Heizung & Klima",
  cover: "Rollos & Vorhänge",
  lock: "Schlösser",
  media_player: "Medien & TV",
  fan: "Ventilatoren",
  vacuum: "Saugroboter",
  scene: "Szenen",
  script: "Skripte",
  alarm_control_panel: "Alarmanlage",
  sensor: "Sensoren",
  binary_sensor: "Kontakte & Melder",
  weather: "Wetter",
  camera: "Kameras",
  button: "Taster",
  calendar: "Kalender",
  todo: "Listen & Aufgaben",
  timer: "Timer",
};

const DOMAIN_LABELS_EN: Record<string, string> = {
  light: "Lights",
  switch: "Switches & Plugs",
  climate: "Climate & Heating",
  cover: "Blinds & Covers",
  lock: "Locks",
  media_player: "Media & TV",
  fan: "Fans",
  vacuum: "Vacuums",
  scene: "Scenes",
  script: "Scripts",
  alarm_control_panel: "Alarm Panel",
  sensor: "Sensors",
  binary_sensor: "Binary Sensors",
  weather: "Weather",
  camera: "Cameras",
  button: "Buttons",
  calendar: "Calendar",
  todo: "To-Do & Lists",
  timer: "Timers",
};

export function domainLabel(domain: string, locale: string): string {
  const de = locale.toLowerCase().startsWith("de");
  const table = de ? DOMAIN_LABELS_DE : DOMAIN_LABELS_EN;
  return table[domain] || domain.replaceAll("_", " ");
}

export const WEEKDAYS = [
  { id: "mon", de: "Mo", en: "Mon" },
  { id: "tue", de: "Di", en: "Tue" },
  { id: "wed", de: "Mi", en: "Wed" },
  { id: "thu", de: "Do", en: "Thu" },
  { id: "fri", de: "Fr", en: "Fri" },
  { id: "sat", de: "Sa", en: "Sat" },
  { id: "sun", de: "So", en: "Sun" },
] as const;

export function allCapsRecord(catalog: CapabilitySpec[], value: boolean): Record<string, boolean> {
  const out: Record<string, boolean> = {};
  for (const cap of catalog) out[cap.id] = value;
  return out;
}

export function buildAllowAllPermissions(catalog: CapabilitySpec[]): RolePermissions {
  return {
    capabilities: allCapsRecord(catalog, true),
    default_domain: "allow",
    domains: {},
    default_area: "allow",
    areas: {},
    floors: {},
    intents: {},
    entities: {},
    schedule: null,
  };
}

export type RoleTemplatePreset = {
  id: string;
  labelDe: string;
  labelEn: string;
  descDe: string;
  descEn: string;
  icon: string;
  color: string;
  build: (catalog: CapabilitySpec[], de: boolean) => Omit<RbacRole, "id">;
};

export const ROLE_TEMPLATES: RoleTemplatePreset[] = [
  {
    id: "kids",
    labelDe: "Kind",
    labelEn: "Child",
    descDe: "Lichter & Medien an, keine Schlösser/Alarm, Heizung mit Bestätigung, Zeitfenster 07–20 Uhr.",
    descEn: "Lights & media allowed, locks/alarm blocked, climate requires confirm, 07:00–20:00 schedule.",
    icon: "baby",
    color: "#D98A2B",
    build: (catalog, de) => {
      const caps = allCapsRecord(catalog, false);
      for (const id of [
        "voice.control",
        "voice.read_status",
        "voice.media_control",
        "voice.timers_lists",
        "voice.calendar_read",
        "ai.chat",
      ]) {
        caps[id] = true;
      }
      return {
        name: de ? "Kind" : "Child",
        description: de
          ? "Sicher für Kinder: keine Schlösser, Alarmanlage oder Administration."
          : "Child-safe role: blocks locks, alarms, and admin settings.",
        color: "#D98A2B",
        icon: "baby",
        builtin: false,
        permissions: {
          capabilities: caps,
          default_domain: "allow",
          domains: {
            lock: "deny",
            alarm_control_panel: "deny",
            camera: "deny",
            climate: "confirm",
            cover: "confirm",
            script: "deny",
          },
          default_area: "allow",
          areas: {},
          floors: {},
          intents: {},
          entities: {},
          schedule: {
            enabled: true,
            from: "07:00",
            until: "20:30",
            days: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
          },
        },
      };
    },
  },
  {
    id: "guest",
    labelDe: "Gast",
    labelEn: "Guest",
    descDe: "Nur Lichter, Medien, Wetter & Sensoren — alles andere blockiert.",
    descEn: "Only lights, media, weather, and sensors — everything else denied.",
    icon: "key-round",
    color: "#3B82F6",
    build: (catalog, de) => {
      const caps = allCapsRecord(catalog, false);
      for (const id of ["voice.control", "voice.read_status", "voice.media_control", "voice.timers_lists", "ai.chat"]) {
        caps[id] = true;
      }
      return {
        name: de ? "Gast" : "Guest",
        description: de
          ? "Besucher-Zugriff auf Lichter, Musik und Wetter ohne Hausverwaltung."
          : "Visitor access to lights, music, and weather without admin rights.",
        color: "#3B82F6",
        icon: "key-round",
        builtin: false,
        permissions: {
          capabilities: caps,
          default_domain: "deny",
          domains: {
            light: "allow",
            media_player: "allow",
            weather: "allow",
            sensor: "allow",
            binary_sensor: "allow",
            timer: "allow",
          },
          default_area: "allow",
          areas: {},
          floors: {},
          intents: {},
          entities: {},
          schedule: null,
        },
      };
    },
  },
  {
    id: "readonly",
    labelDe: "Nur Lesen",
    labelEn: "Read-Only",
    descDe: "Darf nur Status, Wetter, Sensoren und Kalender abfragen — keine Steuerung.",
    descEn: "Query status, weather, sensors, and calendar only — no device control.",
    icon: "eye",
    color: "#14B8A6",
    build: (catalog, de) => {
      const caps = allCapsRecord(catalog, false);
      for (const id of ["voice.read_status", "voice.calendar_read", "ai.chat", "ai.web_lookup"]) {
        caps[id] = true;
      }
      return {
        name: de ? "Nur Lesen" : "Read-Only",
        description: de
          ? "Status- & Sensor-Abfragen erlaubt, keinerlei Schaltvorgänge."
          : "Status and sensor queries only; all device mutations denied.",
        color: "#14B8A6",
        icon: "eye",
        builtin: false,
        permissions: {
          capabilities: caps,
          default_domain: "deny",
          domains: {
            sensor: "allow",
            binary_sensor: "allow",
            weather: "allow",
            calendar: "allow",
          },
          default_area: "allow",
          areas: {},
          floors: {},
          intents: {
            HassGetState: "allow",
            HassClimateGetTemperature: "allow",
          },
          entities: {},
          schedule: null,
        },
      };
    },
  },
  {
    id: "admin",
    labelDe: "Admin",
    labelEn: "Admin",
    descDe: "Uneingeschränkte Rechte für Steuerung, KI, Regeln und alle Einstellungen.",
    descEn: "Unrestricted access across control, AI, rules, and every setting.",
    icon: "crown",
    color: "#7B61FF",
    build: (catalog, de) => ({
      name: "Admin",
      description: de
        ? "Vollzugriff für Haushalts-Administratoren (auch wenn User eingeschränkt wird)."
        : "Full access for household admins even when User is restricted.",
      color: "#7B61FF",
      icon: "crown",
      builtin: false,
      permissions: buildAllowAllPermissions(catalog),
    }),
  },
];

export function slugifyId(raw: string, prefix: string, existing: Set<string>): string {
  const base = raw
    .toLowerCase()
    .replaceAll("ä", "ae")
    .replaceAll("ö", "oe")
    .replaceAll("ü", "ue")
    .replaceAll("ß", "ss")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 36);
  let candidate = base || `${prefix}-${Date.now().toString(36)}`;
  let i = 2;
  while (existing.has(candidate)) {
    candidate = `${base || prefix}-${i}`;
    i += 1;
  }
  return candidate;
}

export function effectLabel(effect: PermEffect, de: boolean): string {
  switch (effect) {
    case "allow":
      return de ? "Erlauben" : "Allow";
    case "confirm":
      return de ? "Bestätigen" : "Confirm";
    case "deny":
      return de ? "Verbieten" : "Deny";
    default: {
      const _never: never = effect;
      return _never;
    }
  }
}

export function rbacCopy(locale: string) {
  const de = locale.toLowerCase().startsWith("de");
  return {
    de,
    navLabel: de ? "Zugriff & Rollen" : "Access & Roles",
    navHint: de
      ? "RBAC-Richtlinien für Personen, Gruppen und Rollen — jede Person startet mit vollen Rechten über die Rolle User."
      : "RBAC policies for people, groups, and roles — every person starts with full permissions via the built-in User role.",
    rbacActive: de ? "RBAC-Durchsetzung aktiv" : "RBAC enforcement active",
    rbacInactive: de ? "RBAC pausiert (alle erlaubt)" : "RBAC paused (allow all)",
    defaultRole: de ? "Standardrolle" : "Default role",
    unknownSpeaker: de ? "Unbekannter Sprecher" : "Unknown speaker",
    tabRoles: de ? "Rollen" : "Roles",
    tabPeople: de ? "Personen" : "People",
    tabGroups: de ? "Gruppen" : "Groups",
    tabSimulator: de ? "Prüfen & Matrix" : "Simulate & Matrix",
    newRole: de ? "Neue Rolle" : "New role",
    newGroup: de ? "Neue Gruppe" : "New group",
    templatesTitle: de ? "Schnellvorlagen" : "Quick templates",
    searchRoles: de ? "Rollen suchen…" : "Search roles…",
    builtinBadge: de ? "Standard" : "Built-in",
    membersCount: (n: number) => (de ? `${n} ${n === 1 ? "Person" : "Personen"}` : `${n} ${n === 1 ? "person" : "people"}`),
    roleName: de ? "Rollenname" : "Role name",
    roleDesc: de ? "Beschreibung" : "Description",
    roleColor: de ? "Farbe" : "Color",
    roleIcon: de ? "Symbol" : "Icon",
    duplicateRole: de ? "Duplizieren" : "Duplicate",
    resetUserRole: de ? "Vollzugriff wiederherstellen" : "Reset to full access",
    deleteRole: de ? "Rolle löschen" : "Delete role",
    confirmDeleteRole: de ? "Rolle dauerhaft löschen?" : "Delete this role permanently?",
    confirmDeleteRoleDesc: de
      ? "Personen und Gruppen verlieren diese Rolle. Personen ohne verbleibende Rolle erhalten automatisch wieder die Standardrolle."
      : "People and groups will lose this role. People without another role automatically fall back to the default role.",
    subCapabilities: de ? "Plattform & KI" : "Platform & AI",
    subDomains: de ? "Geräte-Typen" : "Device domains",
    subSpatial: de ? "Räume & Geräte" : "Rooms & devices",
    subIntentsSchedule: de ? "Intents & Zeitplan" : "Intents & schedule",
    capVoice: de ? "Sprachsteuerung & Alltag" : "Voice control & daily",
    capAi: de ? "KI, Chat & Wissen" : "AI, chat & knowledge",
    capAdmin: de ? "Administration & Einstellungen" : "Administration & settings",
    enableAll: de ? "Alle an" : "All on",
    disableAll: de ? "Alle aus" : "All off",
    defaultDomainTitle: de ? "Standard für alle Geräte-Typen ohne Ausnahme" : "Default for all device domains without override",
    defaultAreaTitle: de ? "Standard für alle Räume ohne Ausnahme" : "Default for all rooms without override",
    inheritDefault: de ? "Standard" : "Inherit",
    resetOverrides: de ? "Ausnahmen leeren" : "Clear overrides",
    searchDomains: de ? "Geräte-Typ filtern…" : "Filter domains…",
    devicesCount: (n: number) => (de ? `${n} Geräte` : `${n} devices`),
    floorsTitle: de ? "Etagen" : "Floors",
    areasTitle: de ? "Räume" : "Rooms",
    entitiesTitle: de ? "Einzelgeräte-Ausnahmen" : "Per-device overrides",
    entitiesHint: de
      ? "Überschreibt Domain- und Raumregeln für ein konkretes Gerät (z. B. Haustürschloss sperren)."
      : "Overrides domain and room policies for one specific device (e.g. lock front door).",
    addEntityOverride: de ? "Gerät hinzufügen…" : "Add device override…",
    noEntityOverrides: de ? "Noch keine Einzelgeräte-Ausnahmen." : "No per-device overrides yet.",
    intentsTitle: de ? "Intent-Ausnahmen" : "Intent overrides",
    intentsHint: de
      ? "Feingranulare Kontrolle pro Intent (z. B. HassClimateSetTemperature bestätigen, HassClimateGetTemperature erlauben)."
      : "Fine-grained control per intent (e.g. confirm HassClimateSetTemperature, allow HassClimateGetTemperature).",
    addIntentOverride: de ? "Intent hinzufügen…" : "Add intent override…",
    noIntentOverrides: de ? "Noch keine Intent-Ausnahmen." : "No intent overrides yet.",
    scheduleTitle: de ? "Aktives Zeitfenster" : "Active time window",
    scheduleHint: de
      ? "Optional: Rolle darf Befehle nur innerhalb dieser Uhrzeiten und Wochentage ausführen."
      : "Optional: allow commands for this role only within these hours and weekdays.",
    scheduleFrom: de ? "Von" : "From",
    scheduleUntil: de ? "Bis" : "Until",
    scheduleDays: de ? "Wochentage" : "Weekdays",
    peopleIntro: de
      ? "Jede Person startet automatisch mit der Standardrolle (User = alle Rechte). Weise direkt eigene Rollen zu oder ordne Personen einer Gruppe zu."
      : "Every person automatically starts with the default role (User = all permissions). Assign roles directly or via groups.",
    addPersonPlaceholder: de ? "Neue Person anlegen (z. B. Max, Oma, Gast)…" : "Add new person (e.g. Max, Guest)…",
    addPersonBtn: de ? "Person anlegen" : "Add person",
    directRoles: de ? "Direkte Rollen" : "Direct roles",
    groupMemberships: de ? "Gruppen" : "Groups",
    effectiveRoles: de ? "Effektive Rollen" : "Effective roles",
    unknownSpeakerDesc: de
      ? "Gilt, wenn Klar Voice keinen bekannten Sprecher erkennt (oder kein Stimmprofil hinterlegt ist)."
      : "Applies when Klar Voice doesn’t recognize a known speaker (or no voiceprint exists).",
    voiceActive: de ? "Stimme aktiv" : "Voiceprint active",
    noVoiceYet: de ? "Ohne Stimmprofil" : "No voiceprint",
    groupsIntro: de
      ? "Bündle Personen in Gruppen (z. B. Kinder, Gäste, Erwachsene) und vergib Rollen zentral an die ganze Gruppe."
      : "Organize people into groups (e.g. Kids, Guests, Adults) and assign roles once to the entire group.",
    groupName: de ? "Gruppenname" : "Group name",
    groupDesc: de ? "Beschreibung" : "Description",
    groupMembers: de ? "Mitglieder" : "Members",
    groupRoles: de ? "Rollen der Gruppe" : "Group roles",
    deleteGroup: de ? "Gruppe löschen" : "Delete group",
    noGroupsYet: de ? "Noch keine Gruppen angelegt. Starte mit einer Schnellvorlage oder lege eine eigene Gruppe an." : "No groups yet. Start with a quick preset or create your own group.",
    simTitle: de ? "Live-Berechtigungsprüfer" : "Live permission simulator",
    simHint: de
      ? "Prüft gegen deinen aktuellen Entwurf — inklusive ungespeicherter Änderungen."
      : "Evaluates against your live draft — including unsaved edits.",
    simModeUtterance: de ? "Sprachbefehl testen" : "Test voice command",
    simModeTarget: de ? "Ziel direkt prüfen" : "Test target directly",
    simPerson: de ? "Person / Gruppe / Sprecher" : "Person / Group / Speaker",
    simUtterancePlaceholder: de ? "z. B. Schließ die Haustür auf" : "e.g. Unlock the front door",
    simRun: de ? "Prüfen" : "Evaluate",
    simMatrixTitle: de ? "Zugriffs-Matrix (Personen & Gruppen × Schlüsselbereiche)" : "Access matrix (People & groups × key areas)",
    verdictAllow: de ? "ERLAUBT" : "ALLOWED",
    verdictConfirm: de ? "BESTÄTIGUNG NÖTIG" : "CONFIRMATION REQUIRED",
    verdictDeny: de ? "BLOCKIERT" : "DENIED",
    saveRbac: de ? "Richtlinien speichern" : "Save policies",
    savedToast: de ? "RBAC-Richtlinien gespeichert und sofort aktiv." : "RBAC policies saved and active immediately.",
  };
}
