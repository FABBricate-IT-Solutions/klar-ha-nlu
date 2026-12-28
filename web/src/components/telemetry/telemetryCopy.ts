/** Lean EN/DE copy and formatting helpers for Next-Gen telemetry & command palette. */

export type TelemetryCopy = {
  quickTrigger: string;
  quickPlaceholder: string;
  quickHint: string;
  quickLiveTitle: string;
  quickParsing: string;
  quickNavTitle: string;
  quickActionsTitle: string;
  quickNoMatches: string;
  quickOpenLab: string;
  quickAskLotse: string;
  quickToggleTheme: string;
  quickOpenLotse: string;
  heroTryPlaceholder: string;
  heroTryRun: string;
  heroLiveSignal: string;
  heroPureNlu: string;
  heroVoiceLlm: string;
  kpiAutonomy: string;
  kpiAutonomySub: string;
  kpiReadiness: string;
  kpiReadinessSub: string;
  kpiThroughput: string;
  kpiRepeatsSub: string;
  kpiNoRepeats: string;
  kpiSpeed: string;
  kpiSpeedSub: string;
  kpiSpeedPure: string;
  corrTitle: string;
  corrSubtitle: string;
  lensHeatmap: string;
  lensScatter: string;
  lensRhythm: string;
  domainsHeading: string;
  areasHeading: string;
  frictionLabel: string;
  smoothLabel: string;
  turnsUnit: string;
  repeatsUnit: string;
  askLotseArea: string;
  askLotseDomain: string;
  scatterSafeZone: string;
  scatterConfidence: string;
  scatterMargin: string;
  scatterEmpty: string;
  heatmapEmpty: string;
  rhythmHeading: string;
  latencyHeading: string;
  latencyEmpty: string;
  speedRatio: string;
  nluLocalLabel: string;
  llmVoiceLabel: string;
  pureNluActive: string;
  pureNluCaption: string;
  analyzeWithLotse: string;
};

const EN: TelemetryCopy = {
  quickTrigger: "Test or jump…",
  quickPlaceholder: "Type a voice command to test live, or jump to a view…",
  quickHint: "Live NLU test · ↑↓ navigate · Enter open · Esc close",
  quickLiveTitle: "Live NLU preview",
  quickParsing: "Parsing locally…",
  quickNavTitle: "Views",
  quickActionsTitle: "Quick actions",
  quickNoMatches: "No matching views — press Enter to inspect this sentence in Lab.",
  quickOpenLab: "Inspect in Lab",
  quickAskLotse: "Ask Lotse",
  quickToggleTheme: "Switch light / dark theme",
  quickOpenLotse: "Open Lotse assistant",
  heroTryPlaceholder: "Test any command right here, e.g. turn on the living room light…",
  heroTryRun: "Test",
  heroLiveSignal: "Live stream",
  heroPureNlu: "Pure NLU · local",
  heroVoiceLlm: "NLU + Voice LLM",
  kpiAutonomy: "NLU autonomy",
  kpiAutonomySub: "executed locally without LLM",
  kpiReadiness: "Home readiness",
  kpiReadinessSub: "high confidence of {total} exposed",
  kpiThroughput: "Turns processed",
  kpiRepeatsSub: "{n} repeats within 30s",
  kpiNoRepeats: "0 repeats within 30s",
  kpiSpeed: "Median NLU speed",
  kpiSpeedSub: "p90 {p90} · deterministic",
  kpiSpeedPure: "0 ms network · ready",
  corrTitle: "Telemetry & correlations",
  corrSubtitle: "See where friction clusters across rooms, domains, confidence margins and time of day.",
  lensHeatmap: "Friction map",
  lensScatter: "Confidence × margin",
  lensRhythm: "24h & latency",
  domainsHeading: "By device domain",
  areasHeading: "By room",
  frictionLabel: "friction",
  smoothLabel: "smooth",
  turnsUnit: "turns",
  repeatsUnit: "repeats",
  askLotseArea: "Inspect room with Lotse",
  askLotseDomain: "Inspect domain with Lotse",
  scatterSafeZone: "Safe execute zone (high confidence & margin)",
  scatterConfidence: "Confidence",
  scatterMargin: "Margin",
  scatterEmpty: "Run a few commands above or via Assist to plot confidence vs. margin.",
  heatmapEmpty: "No room or domain correlations recorded yet — try a sample command above.",
  rhythmHeading: "24-hour activity vs. friction",
  latencyHeading: "NLU parse latency distribution",
  latencyEmpty: "No parse latency samples yet.",
  speedRatio: "{x}× faster than LLM",
  nluLocalLabel: "Local Rust NLU (p50)",
  llmVoiceLabel: "Voice LLM (p50)",
  pureNluActive: "Pure NLU mode active",
  pureNluCaption: "Zero LLM calls — ideal for low-power hardware with sub-millisecond deterministic parsing.",
  analyzeWithLotse: "Diagnose with Lotse",
};

const DE: TelemetryCopy = {
  quickTrigger: "Testen oder springen…",
  quickPlaceholder: "Sprachbefehl live testen oder direkt zu einer Ansicht springen…",
  quickHint: "Live-NLU-Test · ↑↓ wählen · Enter öffnen · Esc schließen",
  quickLiveTitle: "Live-NLU-Vorschau",
  quickParsing: "Parst lokal…",
  quickNavTitle: "Ansichten",
  quickActionsTitle: "Schnellaktionen",
  quickNoMatches: "Keine passende Ansicht — Enter öffnet diesen Satz direkt im Labor.",
  quickOpenLab: "Im Labor prüfen",
  quickAskLotse: "Lotse fragen",
  quickToggleTheme: "Hell-/Dunkelmodus wechseln",
  quickOpenLotse: "Lotse öffnen",
  heroTryPlaceholder: "Teste einen Befehl direkt hier, z. B. Licht im Wohnzimmer an…",
  heroTryRun: "Testen",
  heroLiveSignal: "Live-Stream",
  heroPureNlu: "Reine NLU · lokal",
  heroVoiceLlm: "NLU + Sprach-LLM",
  kpiAutonomy: "NLU-Autarkie",
  kpiAutonomySub: "lokal ausgeführt ohne LLM",
  kpiReadiness: "Haus-Bereitschaft",
  kpiReadinessSub: "sicher erkannt von {total} sichtbar",
  kpiThroughput: "Verarbeitete Turns",
  kpiRepeatsSub: "{n} Wiederholungen < 30s",
  kpiNoRepeats: "0 Wiederholungen < 30s",
  kpiSpeed: "NLU-Tempo (p50)",
  kpiSpeedSub: "p90 {p90} · deterministisch",
  kpiSpeedPure: "0 ms Netz · bereit",
  corrTitle: "Telemetrie & Korrelation",
  corrSubtitle: "Erkenne sofort, wo Reibung nach Raum, Geräteklasse, Konfidenz-Abstand und Uhrzeit entsteht.",
  lensHeatmap: "Friktions-Matrix",
  lensScatter: "Konfidenz × Margin",
  lensRhythm: "24h & Latenz",
  domainsHeading: "Nach Geräteklasse",
  areasHeading: "Nach Raum",
  frictionLabel: "Reibung",
  smoothLabel: "glatt",
  turnsUnit: "Turns",
  repeatsUnit: "Wdh.",
  askLotseArea: "Raum mit Lotse prüfen",
  askLotseDomain: "Geräteklasse mit Lotse prüfen",
  scatterSafeZone: "Sichere Execute-Zone (hohe Konfidenz & Margin)",
  scatterConfidence: "Konfidenz",
  scatterMargin: "Abstand (Margin)",
  scatterEmpty: "Teste oben ein paar Befehle oder sprich mit Assist, um Konfidenz × Margin zu sehen.",
  heatmapEmpty: "Noch keine Raum- oder Domain-Korrelationen erfasst — teste oben direkt einen Beispielsatz.",
  rhythmHeading: "24-Stunden-Rhythmus vs. Reibung",
  latencyHeading: "NLU-Parse-Latenzverteilung",
  latencyEmpty: "Noch keine Latenz-Messwerte vorhanden.",
  speedRatio: "{x}× schneller als LLM",
  nluLocalLabel: "Lokale Rust-NLU (p50)",
  llmVoiceLabel: "Sprach-LLM (p50)",
  pureNluActive: "Reiner NLU-Modus aktiv",
  pureNluCaption: "Keine LLM-Aufrufe — ideal für schwache Hardware mit deterministischem Sub-Millisekunden-Parsing.",
  analyzeWithLotse: "Mit Lotse analysieren",
};

export function telemetryCopy(locale: string): TelemetryCopy {
  return locale === "de" || locale.startsWith("de-") ? DE : EN;
}

export function formatLatencyUs(us: number): string {
  if (!Number.isFinite(us) || us <= 0) return "< 0.1 ms";
  if (us < 1000) return `${Math.round(us)} µs`;
  const ms = us / 1000;
  return ms < 10 ? `${ms.toFixed(1)} ms` : `${Math.round(ms)} ms`;
}

export function formatPct(rate: number): string {
  if (!Number.isFinite(rate)) return "0%";
  return `${Math.round(Math.max(0, Math.min(1, rate)) * 100)}%`;
}

export function totalTraceUs(stages?: { duration_us: number }[]): number {
  if (!stages?.length) return 0;
  return stages.reduce((sum, stage) => sum + (Number.isFinite(stage.duration_us) ? stage.duration_us : 0), 0);
}
