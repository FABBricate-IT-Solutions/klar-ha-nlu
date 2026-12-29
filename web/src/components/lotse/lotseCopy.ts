import type { Messages } from "../../i18n";
import type { TrainerPageContext } from "../../types";

/** Lean en/de copy for Lotse UX polish (same pattern as doctorCopy.ts to keep 65 locale packs small). */

export type LotseCopy = {
  stop: string;
  retry: string;
  copy: string;
  copied: string;
  expand: string;
  collapse: string;
  wide: string;
  narrow: string;
  running: string;
  awaitingConsent: string;
  denied: string;
  errorPrefix: string;
  allowedTools: string;
  contextLabel: string;
  composerHint: string;
  consentBannerTitle: string;
  consentBannerHint: string;
  consentComposerPlaceholder: string;
  consentReplyInvalid: string;
  openInLab: string;
  inspectEntity: string;
  askLotse: string;
  yoloConfirmAction: string;
  yoloCancelAction: string;
  showingCount: string;
  noChanges: string;
  healthTitle: string;
  healthSync: string;
  healthWyoming: string;
  healthOverlay: string;
  healthLlm: string;
  online: string;
  offline: string;
  missingArea: string;
  weakName: string;
  suggestAssign: string;
  promptHealth: string;
  promptRecentMisses: string;
  promptCurrentEntity: string;
  promptExplainRules: string;
  promptNoCodeBuilder: string;
  promptHousePolicy: string;
  promptLabDebug: string;
  dismissedHidden: string;
  restoreDismissed: string;
  allDomains: string;
  themeToggle: string;
  toolTitles: Record<string, string>;
};

const EN: LotseCopy = {
  stop: "Stop",
  retry: "Retry",
  copy: "Copy",
  copied: "Copied",
  expand: "Details",
  collapse: "Hide",
  wide: "Wider panel",
  narrow: "Compact panel",
  running: "Running…",
  awaitingConsent: "Waiting for approval",
  denied: "Denied",
  errorPrefix: "Error",
  allowedTools: "{n} tools allowed",
  contextLabel: "Viewing",
  composerHint: "Enter to send · Shift+Enter for new line",
  consentBannerTitle: "Approval required: {tool}",
  consentBannerHint: "Click an action above or reply “yes” / “do it” / “no”.",
  consentComposerPlaceholder: "Approval pending — click above or type “yes” / “do it” / “no”…",
  consentReplyInvalid: "Waiting for approval on “{tool}”: click an approval button or reply “yes” / “do it” / “no”.",
  openInLab: "Open in Lab",
  inspectEntity: "Inspect",
  askLotse: "Ask Lotse",
  yoloConfirmAction: "Enable YOLO (30m)",
  yoloCancelAction: "Keep asking",
  showingCount: "Showing {shown} of {total}",
  noChanges: "No dry-run differences reported.",
  healthTitle: "System diagnostics",
  healthSync: "Home sync",
  healthWyoming: "Wyoming",
  healthOverlay: "Overlay",
  healthLlm: "LLM",
  online: "Online",
  offline: "Offline",
  missingArea: "No room",
  weakName: "Weak name",
  suggestAssign: "Assign {room}",
  promptHealth: "Run a quick system check: sync, gaps, and recent misses.",
  promptRecentMisses: "Review my recent rejected or clarified sentences and suggest fixes.",
  promptCurrentEntity: "Inspect {entity} and tell me if its room, aliases, or flags need improvement.",
  promptExplainRules: "Summarize my active matchers, seeds, and house policies.",
  promptNoCodeBuilder: "Build a 67-language No-Code pattern for me (e.g. movie mode brightness in any room).",
  promptHousePolicy: "Create a house policy that asks for confirmation before closing living room blinds.",
  promptLabDebug: "Help me debug why a spoken sentence didn't match as expected.",
  dismissedHidden: "{n} dismissed suggestion(s) hidden.",
  restoreDismissed: "Show dismissed",
  allDomains: "All",
  themeToggle: "Toggle light/dark theme",
  toolTitles: {
    get_health: "System diagnostics",
    list_gaps: "Check unmapped devices",
    search_house: "Search house",
    get_entity: "Inspect device",
    list_areas: "List rooms",
    list_floors: "List floors",
    count_house: "House overview",
    list_matchers: "List matchers",
    list_policies: "House policies",
    list_seeds: "Safety seeds",
    list_speech: "Speech bank",
    list_languages: "Assist languages",
    list_lexicon_paths: "Lexicon paths",
    get_lexicon: "Read lexicon overlay",
    list_phrases: "Custom sentences",
    list_turns: "Assist journal",
    try_sentence: "Dry-run sentence",
    validate_proposal: "Validate proposal",
    explain_klar: "Klar guide",
    list_engine: "Engine settings",
    apply_area: "Assign room",
    apply_aliases: "Add aliases",
    apply_entity: "Update device",
    apply_house: "Update house policies",
    apply_match: "Update matchers",
    apply_lexicon: "Update lexicon",
    apply_phrases: "Update custom sentences",
    apply_speech: "Update speech bank",
    apply_engine: "Update engine settings",
    apply_ui: "Update appearance",
  },
};

const DE: LotseCopy = {
  stop: "Stopp",
  retry: "Erneut versuchen",
  copy: "Kopieren",
  copied: "Kopiert",
  expand: "Details",
  collapse: "Einklappen",
  wide: "Breiteres Panel",
  narrow: "Kompaktes Panel",
  running: "Läuft…",
  awaitingConsent: "Wartet auf Freigabe",
  denied: "Abgelehnt",
  errorPrefix: "Fehler",
  allowedTools: "{n} Tools erlaubt",
  contextLabel: "Ansicht",
  composerHint: "Enter senden · Shift+Enter Umbruch",
  consentBannerTitle: "Freigabe erforderlich: {tool}",
  consentBannerHint: "Button wählen oder „ja“ / „mach das“ / „nein“ antworten.",
  consentComposerPlaceholder: "Freigabe offen — Button wählen oder „ja“ / „mach das“ / „nein“ tippen…",
  consentReplyInvalid: "Freigabe für „{tool}“ ausstehend: Bitte Button wählen oder „ja“ / „mach das“ / „nein“ antworten.",
  openInLab: "Im Labor öffnen",
  inspectEntity: "Prüfen",
  askLotse: "Lotse fragen",
  yoloConfirmAction: "YOLO aktivieren (30 Min.)",
  yoloCancelAction: "Weiter fragen",
  showingCount: "{shown} von {total} angezeigt",
  noChanges: "Keine Abweichungen im Probelauf.",
  healthTitle: "System-Diagnose",
  healthSync: "Home-Sync",
  healthWyoming: "Wyoming",
  healthOverlay: "Overlay",
  healthLlm: "LLM",
  online: "Aktiv",
  offline: "Aus",
  missingArea: "Kein Raum",
  weakName: "Schwacher Name",
  suggestAssign: "Nach {room}",
  promptHealth: "Mach einen schnellen System-Check: Home-Sync, offene Lücken und letzte Fehler.",
  promptRecentMisses: "Analysiere meine letzten abgelehnten oder unklaren Sätze und schlag Fixes vor.",
  promptCurrentEntity: "Prüfe {entity}: Passen Raum, Aliase und Flags oder sollte ich etwas verbessern?",
  promptExplainRules: "Fasse meine aktiven Matcher, Safety-Seeds und Hausregeln kurz zusammen.",
  promptNoCodeBuilder: "Erstelle mir eine 67-Sprachen No-Code-Regel (z. B. Kino-Licht mit Helligkeit pro Raum).",
  promptHousePolicy: "Erstelle eine Hausregel, die vor dem Schließen der Rollos im Wohnzimmer nachfragt.",
  promptLabDebug: "Hilf mir herauszufinden, warum ein gesprochener Satz nicht wie erwartet greift.",
  dismissedHidden: "{n} ausgeblendete Zuordnung(en) verborgen.",
  restoreDismissed: "Wieder anzeigen",
  allDomains: "Alle",
  themeToggle: "Hell-/Dunkelmodus umschalten",
  toolTitles: {
    get_health: "System-Diagnose",
    list_gaps: "Offene Lücken prüfen",
    search_house: "Haus durchsuchen",
    get_entity: "Gerät prüfen",
    list_areas: "Räume laden",
    list_floors: "Etagen laden",
    count_house: "Haus-Übersicht",
    list_matchers: "Matcher prüfen",
    list_policies: "Hausregeln laden",
    list_seeds: "Safety-Seeds laden",
    list_speech: "Sprachbank laden",
    list_languages: "Assist-Sprachen",
    list_lexicon_paths: "Lexikon-Pfade",
    get_lexicon: "Lexikon-Overlay",
    list_phrases: "Eigene Sätze",
    list_turns: "Gesprächsjournal",
    try_sentence: "Satz testen",
    validate_proposal: "Vorschlag prüfen",
    explain_klar: "Klar-Leitfaden",
    list_engine: "Engine-Einstellungen",
    apply_area: "Raum zuweisen",
    apply_aliases: "Aliase hinzufügen",
    apply_entity: "Gerät anpassen",
    apply_house: "Hausregeln speichern",
    apply_match: "Matcher anpassen",
    apply_lexicon: "Lexikon anpassen",
    apply_phrases: "Eigene Sätze speichern",
    apply_speech: "Sprachbank speichern",
    apply_engine: "Engine-Einstellungen speichern",
    apply_ui: "Darstellung ändern",
  },
};

export function lotseCopy(locale?: string): LotseCopy {
  return (locale || "").toLowerCase().startsWith("de") ? DE : EN;
}

export function fillLotse(template: string, vars: Record<string, string>): string {
  return template.replace(/\{(\w+)\}/g, (_, key: string) => vars[key] ?? `{${key}}`);
}

export function toolTitle(name: string, copy: LotseCopy): string {
  return copy.toolTitles[name] || name.replaceAll("_", " ");
}

export function shortModel(model?: string): string {
  if (!model) return "LLM";
  if (/gemma-4-26b/i.test(model) && /mtp/i.test(model)) return "Gemma 26B MTP";
  return model.replace(/-GGUF$/i, "");
}

export function contextBadge(pageContext: TrainerPageContext | undefined, t: Messages): string {
  if (!pageContext?.tab) return "";
  const tabLabel = (() => {
    switch (pageContext.tab) {
      case "home":
        return t.home;
      case "conversations":
        return t.conversations;
      case "rules":
        return t.rules;
      case "house":
        return t.house;
      case "lab":
        return t.lab;
      case "settings":
        return t.settings;
      default:
        return pageContext.tab;
    }
  })();
  if (pageContext.entity_id) return `${tabLabel} · ${pageContext.entity_id}`;
  if (pageContext.subview) return `${tabLabel} · ${pageContext.subview}`;
  return tabLabel;
}

export function starterPrompts(
  t: Messages,
  locale: string | undefined,
  pageContext?: TrainerPageContext,
  leftoverCount = 0,
): string[] {
  const copy = lotseCopy(locale);
  const list: string[] = [];
  if (pageContext?.entity_id) {
    list.push(fillLotse(copy.promptCurrentEntity, { entity: pageContext.entity_id }));
  }
  if (leftoverCount > 0 || pageContext?.tab === "house") {
    list.push(t.trainerPromptGaps);
  }
  if (pageContext?.tab === "conversations") {
    list.push(copy.promptRecentMisses);
  }
  if (pageContext?.tab === "rules") {
    if (pageContext.subview === "sentences") {
      list.push(copy.promptNoCodeBuilder);
      list.push(t.trainerPromptSlang);
      list.push(copy.promptLabDebug);
    } else {
      list.push(copy.promptExplainRules);
      list.push(copy.promptHousePolicy);
      list.push(copy.promptNoCodeBuilder);
    }
  }
  if (pageContext?.tab === "lab") {
    list.push(copy.promptLabDebug);
  }
  list.push(copy.promptHealth);
  list.push(t.trainerPromptMatchers);
  list.push(t.trainerPromptSlang);
  return Array.from(new Set(list)).slice(0, 4);
}
