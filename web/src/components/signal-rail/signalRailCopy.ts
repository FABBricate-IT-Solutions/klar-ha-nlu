import type { Locale } from "../../types";

export type MatcherPhase = "specialists" | "scenes" | "rooms" | "grounding" | "session";

export interface MatcherMeta {
  phase: MatcherPhase;
  labelEn: string;
  labelDe: string;
  descEn: string;
  descDe: string;
}

export const MATCHER_META: Record<string, MatcherMeta> = {
  laundry_switch: { phase: "specialists", labelEn: "Appliance status", labelDe: "Haushaltsgeräte", descEn: "Washer/dryer state & smart plug switches", descDe: "Waschmaschine, Trockner & Steckdosen-Status" },
  timer: { phase: "specialists", labelEn: "Timers", labelDe: "Timer & Wecker", descEn: "Start, cancel, pause and query countdowns", descDe: "Countdown starten, pausieren, abfragen & stoppen" },
  calendar: { phase: "specialists", labelEn: "Calendar", labelDe: "Kalender", descEn: "Read upcoming events or add new appointments", descDe: "Termine abfragen oder neue Einträge anlegen" },
  list: { phase: "specialists", labelEn: "Lists", labelDe: "Listen", descEn: "Add, complete or remove shopping/todo items", descDe: "Einkaufs- & Aufgabenlisten bearbeiten" },
  media: { phase: "specialists", labelEn: "Media & Volume", labelDe: "Medien & Lautstärke", descEn: "Play, pause, skip, mute and volume steps", descDe: "Wiedergabe, Pause, Weiter & Lautstärke" },
  named_scene: { phase: "scenes", labelEn: "Named scenes", labelDe: "Benannte Szenen", descEn: "Activate matching scenes or scripts by name", descDe: "Aktiviert passende Szenen oder Skripte" },
  all_lights: { phase: "scenes", labelEn: "All lights", labelDe: "Alle Lichter", descEn: "Whole-home light commands (all on/off)", descDe: "Hausweite Lichtbefehle (alle an/aus)" },
  follow_named: { phase: "scenes", labelEn: "Follow-up named", labelDe: "Folgebefehl benannt", descEn: "Follow-up action on a named entity", descDe: "Direkte Folgeaktion auf ein benanntes Gerät" },
  preferred_area_command: { phase: "rooms", labelEn: "Satellite room", labelDe: "Satelliten-Raum", descEn: "Applies to the room where the voice satellite heard you", descDe: "Nutzt den Raum des sprechenden Voice-Satelliten" },
  area_command: { phase: "rooms", labelEn: "Room command", labelDe: "Raum-Befehl", descEn: "Control a device class in an explicit room", descDe: "Steuert eine Geräteklasse in einem genannten Raum" },
  floor_command: { phase: "rooms", labelEn: "Floor command", labelDe: "Etagen-Befehl", descEn: "Control devices across a whole floor", descDe: "Steuert Geräte auf einer gesamten Etage" },
  query_area: { phase: "rooms", labelEn: "Room sensor query", labelDe: "Raum-Abfrage", descEn: "Temperature, humidity, windows or lights in a room", descDe: "Temperatur, Luftfeuchte, Fenster oder Lichter im Raum" },
  query_ungrounded: { phase: "rooms", labelEn: "General query", labelDe: "Allgemeine Abfrage", descEn: "Home-wide state queries without a specific room", descDe: "Hausweite Statusabfragen ohne konkreten Raum" },
  multi_area: { phase: "rooms", labelEn: "Multi-room", labelDe: "Mehrere Räume", descEn: "Parallel commands spanning two or more rooms", descDe: "Befehle über mehrere Räume in einem Satz" },
  grounded_entities: { phase: "grounding", labelEn: "Exact devices", labelDe: "Exakte Geräte", descEn: "High-confidence match against Assist entities & aliases", descDe: "Sicherer Treffer auf Assist-Geräte & Aliase" },
  grounded_ambiguous: { phase: "grounding", labelEn: "Ambiguous devices", labelDe: "Mehrdeutige Geräte", descEn: "Triggers clarification when multiple devices tie", descDe: "Löst Rückfrage aus, wenn mehrere Geräte gleich stark passen" },
  grounded_areas: { phase: "grounding", labelEn: "Grounded rooms", labelDe: "Raum-Grounding", descEn: "Resolves room-level intent via Home Graph", descDe: "Löst Raum-Kontext über den Home-Graph auf" },
  session_climate_cover: { phase: "session", labelEn: "Session climate/cover", labelDe: "Kontext Klima/Rollladen", descEn: "Follow-up temperature or blind adjustments", descDe: "Folge-Befehle für Heizung oder Rollläden" },
  session_entities: { phase: "session", labelEn: "Session device", labelDe: "Kontext-Gerät", descEn: "Pronouns like 'it' or 'brighter' on last device", descDe: "Bezug wie ‚es‘ oder ‚heller‘ auf das letzte Gerät" },
  session_areas: { phase: "session", labelEn: "Session room", labelDe: "Kontext-Raum", descEn: "Keeps the active room for quick follow-ups", descDe: "Behält den letzten Raum für Folgebefehle bei" },
  light_rooms_clarify: { phase: "session", labelEn: "Light clarify", labelDe: "Licht-Rückfrage", descEn: "Asks which room when 'light' has no room context", descDe: "Fragt nach dem Raum, wenn ‚Licht‘ ohne Kontext kommt" },
  fallback_temperature: { phase: "session", labelEn: "Temp fallback", labelDe: "Klima-Fallback", descEn: "Routes bare temperature phrases to preferred climate", descDe: "Leitet reine Temperaturwerte an den Haupt-Thermostat" },
  fallback_cover: { phase: "session", labelEn: "Cover fallback", labelDe: "Rollladen-Fallback", descEn: "Handles cover/blind keywords without room", descDe: "Fängt Rollladen-/Jalousie-Befehle ohne Raum auf" },
  leftover_command: { phase: "session", labelEn: "Leftover safety net", labelDe: "Auffang-Matcher", descEn: "Last deterministic check before clarify/reject", descDe: "Letzter deterministischer Prüf-Schritt vor Rückfrage/Abbruch" },
};

export type PatternBlockKind = "verb" | "slot" | "value" | "literal";

export interface ParsedPatternToken {
  raw: string;
  kind: PatternBlockKind;
  labelEn: string;
  labelDe: string;
  slotArg?: string;
  baseType?: "number" | "any";
}

export interface PaletteItem {
  raw: string;
  kind: PatternBlockKind;
  group: "verbs" | "home" | "values";
  labelEn: string;
  labelDe: string;
  hintEn: string;
  hintDe: string;
}

export const PATTERN_PALETTE: PaletteItem[] = [
  { raw: "{verb:on}", kind: "verb", group: "verbs", labelEn: "Turn on", labelDe: "Einschalten", hintEn: "an · turn on · allumer…", hintDe: "an · einschalten · turn on…" },
  { raw: "{verb:off}", kind: "verb", group: "verbs", labelEn: "Turn off", labelDe: "Ausschalten", hintEn: "aus · turn off · éteindre…", hintDe: "aus · ausschalten · turn off…" },
  { raw: "{verb:toggle}", kind: "verb", group: "verbs", labelEn: "Toggle", labelDe: "Umschalten", hintEn: "toggle · umschalten…", hintDe: "umschalten · toggle…" },
  { raw: "{verb:open}", kind: "verb", group: "verbs", labelEn: "Open", labelDe: "Öffnen", hintEn: "open · öffnen · ouvrir…", hintDe: "öffnen · auf · open…" },
  { raw: "{verb:close}", kind: "verb", group: "verbs", labelEn: "Close", labelDe: "Schließen", hintEn: "close · schließen · fermer…", hintDe: "schließen · zu · close…" },
  { raw: "{verb:up}", kind: "verb", group: "verbs", labelEn: "Up / Higher", labelDe: "Hoch / Heller", hintEn: "brighter · louder · warmer…", hintDe: "heller · lauter · wärmer…" },
  { raw: "{verb:down}", kind: "verb", group: "verbs", labelEn: "Down / Dim", labelDe: "Runter / Dimmen", hintEn: "dim · quieter · cooler…", hintDe: "dimmen · leiser · kälter…" },
  { raw: "{verb:set}", kind: "verb", group: "verbs", labelEn: "Set", labelDe: "Setzen", hintEn: "set · stellen · mettre…", hintDe: "stellen · setzen · set…" },
  { raw: "{verb:query}", kind: "verb", group: "verbs", labelEn: "Query", labelDe: "Abfragen", hintEn: "is · status · how warm…", hintDe: "ist · wie warm · status…" },
  { raw: "{area}", kind: "slot", group: "home", labelEn: "Room", labelDe: "Raum", hintEn: "Matches any room & alias", hintDe: "Erkennt jeden Raum & Alias" },
  { raw: "{floor}", kind: "slot", group: "home", labelEn: "Floor", labelDe: "Etage", hintEn: "Matches any floor", hintDe: "Erkennt jede Etage" },
  { raw: "{entity}", kind: "slot", group: "home", labelEn: "Device", labelDe: "Gerät", hintEn: "Matches any Assist entity", hintDe: "Erkennt jedes Assist-Gerät" },
  { raw: "{domain}", kind: "slot", group: "home", labelEn: "Device class", labelDe: "Geräteklasse", hintEn: "light · climate · cover (67 langs)", hintDe: "Licht · Heizung · Rollladen (67 Spr.)" },
  { raw: "{number}", kind: "value", group: "values", labelEn: "Number / %", labelDe: "Zahl / Wert", hintEn: "Digits or number words (67 langs)", hintDe: "Ziffern & Zahlwörter (67 Spr.)" },
  { raw: "{color}", kind: "value", group: "values", labelEn: "Color", labelDe: "Farbe", hintEn: "Color names (67 langs)", hintDe: "Farbnamen in allen 67 Sprachen" },
  { raw: "{any}", kind: "value", group: "values", labelEn: "Free text", labelDe: "Freitext", hintEn: "Captures item or note words", hintDe: "Erfasst Listeneintrag oder Notiz" },
];

export interface PatternPreset {
  id: string;
  labelEn: string;
  labelDe: string;
  phrase: string;
  intent: string;
}

export const PATTERN_PRESETS: PatternPreset[] = [
  { id: "cinema", labelEn: "Cinema lighting in room", labelDe: "Kino-Licht im Raum", phrase: "kino|filmabend {area} {number:brightness}", intent: "HassLightSet" },
  { id: "universal_on", labelEn: "Universal device on (67 langs)", labelDe: "Universell einschalten (67 Spr.)", phrase: "{verb:on} {domain} {area}", intent: "HassTurnOn" },
  { id: "color_mood", labelEn: "Mood color in room", labelDe: "Stimmungsfarbe im Raum", phrase: "{area} {color} {number:brightness}", intent: "HassLightSet" },
  { id: "temp_room", labelEn: "Room comfort temperature", labelDe: "Wohlfühl-Temperatur im Raum", phrase: "gemütlich|cozy {area} {number:temperature}", intent: "HassClimateSetTemperature" },
];

const PALETTE_BY_RAW = new Map(PATTERN_PALETTE.map((item) => [item.raw, item]));

export function parsePatternTokens(phrase: string): ParsedPatternToken[] {
  const out: ParsedPatternToken[] = [];
  const trimmed = phrase.trim();
  if (!trimmed) return out;
  const regex = /\{[^}]+\}|\S+/g;
  for (const match of trimmed.matchAll(regex)) {
    const raw = match[0];
    if (raw.startsWith("{") && raw.endsWith("}")) {
      const inner = raw.slice(1, -1).trim().toLowerCase();
      const [base, arg] = inner.split(":");
      const direct = PALETTE_BY_RAW.get(`{${inner}}`);
      if (direct) {
        out.push({
          raw,
          kind: direct.kind,
          labelEn: direct.labelEn,
          labelDe: direct.labelDe,
          baseType: base === "number" || base === "any" ? base : undefined,
        });
      } else if (base === "number" || base === "any") {
        const baseMeta = PALETTE_BY_RAW.get(`{${base}}`);
        out.push({
          raw,
          kind: "value",
          labelEn: baseMeta?.labelEn ?? base,
          labelDe: baseMeta?.labelDe ?? base,
          slotArg: arg,
          baseType: base,
        });
      } else if (base === "verb") {
        out.push({ raw, kind: "verb", labelEn: `Verb: ${arg ?? "?"}`, labelDe: `Aktion: ${arg ?? "?"}` });
      } else {
        out.push({ raw, kind: "slot", labelEn: inner, labelDe: inner });
      }
    } else {
      out.push({ raw, kind: "literal", labelEn: raw, labelDe: raw });
    }
  }
  return out;
}

export function serializePatternTokens(tokens: ParsedPatternToken[]): string {
  return tokens.map((token) => token.raw).join(" ");
}

export interface LexiconPathMeta {
  path: string;
  labelEn: string;
  labelDe: string;
}

export const LEXICON_PATH_META: LexiconPathMeta[] = [
  { path: "nouns.light_nouns", labelEn: "Light nouns", labelDe: "Licht-Nomen" },
  { path: "nouns.curtain_nouns", labelEn: "Blind & curtain nouns", labelDe: "Rollladen- & Vorhang-Nomen" },
  { path: "nouns.fan_nouns", labelEn: "Fan nouns", labelDe: "Ventilator-Nomen" },
  { path: "nouns.media_nouns", labelEn: "Media & TV nouns", labelDe: "Medien- & TV-Nomen" },
  { path: "nouns.door_nouns", labelEn: "Door & lock nouns", labelDe: "Tür- & Schloss-Nomen" },
  { path: "nouns.timer_nouns", labelEn: "Timer & alarm nouns", labelDe: "Timer- & Wecker-Nomen" },
  { path: "nouns.list_nouns", labelEn: "List nouns", labelDe: "Listen-Nomen" },
  { path: "nouns.calendar_nouns", labelEn: "Calendar nouns", labelDe: "Kalender-Nomen" },
  { path: "cues.on_words", labelEn: "Turn-on words", labelDe: "Einschalt-Wörter" },
  { path: "cues.off_words", labelEn: "Turn-off words", labelDe: "Ausschalt-Wörter" },
  { path: "cues.open_words", labelEn: "Open words", labelDe: "Öffnen-Wörter" },
  { path: "cues.close_words", labelEn: "Close words", labelDe: "Schließen-Wörter" },
  { path: "cues.extra_device_nouns", labelEn: "Extra device nouns", labelDe: "Zusätzliche Geräte-Nomen" },
];

export function lexiconPathLabel(path: string, locale: Locale): string {
  const entry = LEXICON_PATH_META.find((item) => item.path === path);
  if (!entry) return path;
  return locale === "de" ? entry.labelDe : entry.labelEn;
}

export function signalRailCopy(locale: Locale) {
  const de = locale === "de";
  return {
    railTitle: de ? "Visuelle Signal-Rail (NLU-Pipeline)" : "Visual Signal-Rail (NLU Pipeline)",
    railSub: de
      ? "Sieh live, wie ein Satz durch deine No-Code-Muster, die 24 kompilierten Rust-Matcher und deine Haus-Policies fließt — null Benchmark-Verlust."
      : "Watch live how a sentence flows through your No-Code patterns, the 24 compiled Rust matchers, and your house policies — zero benchmark overhead.",
    xrayPlaceholder: de
      ? "Satz live durch die Signal-Rail schicken, z. B. Licht im Wohnzimmer an…"
      : "Send a sentence through the Signal-Rail, e.g. turn on the living room light…",
    xrayRun: de ? "Röntgen" : "Trace live",
    xrayRunning: de ? "Prüfe…" : "Tracing…",
    stageInput: de ? "1. Satz & Tokens" : "1. Input & Tokens",
    stageNoCode: de ? "2. No-Code Muster" : "2. No-Code Patterns",
    stageMatchers: de ? "3. Core-Matcher (24)" : "3. Core Matchers (24)",
    stageLexicon: de ? "4. Lexikon & Seeds" : "4. Lexicon & Seeds",
    stageBand: de ? "5. Haus-Policy & Band" : "5. House Policy & Band",
    packsBadge: de ? "67 Sprachpakete" : "67 packs",
    houseRulesCount: (n: number) => (de ? (n === 1 ? "1 Regel" : `${n} Regeln`) : (n === 1 ? "1 rule" : `${n} rules`)),
    phaseAll: de ? "Alle (24)" : "All (24)",
    phaseSpecialists: de ? "Spezialisten" : "Specialists",
    phaseScenes: de ? "Szenen & Alle" : "Scenes & All",
    phaseRooms: de ? "Räume & Etagen" : "Rooms & Floors",
    phaseGrounding: de ? "Geräte-Grounding" : "Device Grounding",
    phaseSession: de ? "Kontext & Fallback" : "Session & Fallback",
    winnerBadge: de ? "Treffer" : "Winner",
    discardedTitle: de ? "Verworfene Kandidaten" : "Discarded candidates",
    disabledBadge: de ? "Aus" : "Off",
    modifiedBadge: de ? "Angepasst" : "Edited",
    overrideCount: de ? "{n} angepasst" : "{n} modified",
    resetMatcher: de ? "Auf Standard zurücksetzen" : "Reset to default",
    resetAllMatchers: de ? "Matcher zurücksetzen" : "Reset matchers",
    unsavedHint: de
      ? "Matcher- oder Hausregel-Änderungen sind lokal vorgemerkt und erst nach dem Speichern aktiv."
      : "Matcher or house-rule edits stay local until you save them to the engine.",
    saveNow: de ? "Jetzt speichern" : "Save changes",
    priorityUp: de ? "Höhere Priorität" : "Higher priority",
    priorityDown: de ? "Niedrigere Priorität" : "Lower priority",
    toggleMatcher: de ? "Matcher umschalten" : "Toggle matcher",
    turnIntoPattern: de ? "Als No-Code-Regel anlegen" : "Create No-Code rule",
    askLotse: de ? "Lotse fragen" : "Ask Lotse",
    activeCount: de ? "{n} / 24 aktiv" : "{n} / 24 active",
    customCount: de ? "{n} eigene Regeln" : "{n} custom rules",
    builderTitle: de ? "Visueller No-Code Muster-Builder" : "Visual No-Code Pattern Builder",
    builderSub: de
      ? "Klicke sprachübergreifende Konzept- & Slot-Bausteine zusammen — eine Regel funktioniert automatisch in allen 67 Sprachen."
      : "Assemble language-agnostic concept & slot blocks — one rule automatically works across all 67 languages.",
    presetsLabel: de ? "Starter-Vorlagen" : "Starter templates",
    railEmpty: de
      ? "Klicke unten Bausteine an oder füge ein Wort hinzu, um dein NLU-Muster zusammenzusetzen."
      : "Click blocks below or add a word to build your NLU pattern.",
    wordPlaceholder: de ? "Wort oder Synonyme (z. B. kino|filmabend)…" : "Word or synonyms (e.g. cinema|movie)…",
    addWord: de ? "Wort hinzufügen" : "Add word",
    clearRail: de ? "Leeren" : "Clear",
    groupVerbs: de ? "Aktion (alle 67 Sprachen)" : "Action concept (all 67 languages)",
    groupHome: de ? "Smart-Home-Slots (auto-extrahiert)" : "Smart-Home slots (auto-extracted)",
    groupValues: de ? "Werte, Farben & Freitext" : "Values, colors & free text",
    targetAction: de ? "Ziel-Intent & feste Slots" : "Target intent & fixed slots",
    slotBinding: de ? "Slot" : "Slot",
    compiledPreview: de ? "Kompiliertes Muster" : "Compiled pattern",
    simTitle: de ? "Multi-Sprach-Live-Simulator" : "Multi-Language Live Simulator",
    simPlaceholder: de ? "Testsatz eingeben, z. B. Filmabend im Wohnzimmer 30 Prozent…" : "Test sentence, e.g. turn on the light in living room…",
    simRun: de ? "Simulieren" : "Simulate",
    simSaveHint: de ? "Speichere die Regel zuerst, um sie live gegen deine Engine zu testen." : "Save the rule first to test it live against your engine.",
    savedRulesTitle: de ? "Aktive visuelle & wörtliche Regeln" : "Active visual & literal rules",
    patternBadge: de ? "67-Sprachen-Muster" : "67-lang pattern",
    literalBadge: de ? "Wörtlich" : "Literal",
  };
}
