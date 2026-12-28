export type VoiceLlmCopy = {
  eyebrow: string;
  title: string;
  subtitle: string;
  tier1Badge: string;
  tier1Title: string;
  tier1Body: string;
  tier2Badge: string;
  tier2Title: string;
  tier2Body: string;
  guardActive: string;
  guardBypassed: string;
  guardBypassWarning: string;
  switchNoThinking: string;
  presetsTitle: string;
  presetsHint: string;
  probeRun: string;
  probeRunning: string;
  probeHint: string;
  gradeInstant: string;
  gradeFast: string;
  gradeSlow: string;
  gradeError: string;
  leakedThinkWarning: string;
  reasoningTrapTitle: string;
  reasoningTrapBody: string;
  replyPreview: string;
  voiceDefaultBadge: string;
  thinkingCaution: string;
};

const EN: VoiceLlmCopy = {
  eyebrow: "NLU-FIRST VOICE ARCHITECTURE",
  title: "Deterministic Rust NLU first — fast No-Thinking LLM only when needed",
  subtitle: "Smart-home control never waits on an LLM. Attach a compact no-thinking model for smalltalk, knowledge, voice refinement, and Lotse.",
  tier1Badge: "< 2 ms · 0 tokens · offline",
  tier1Title: "Tier 1 · Rust NLU Engine (Always Primary)",
  tier1Body: "Lights, climate, covers, timers, lists, scenes, sensors & 67-language No-Code patterns run deterministically without any LLM.",
  tier2Badge: "Optional · No-Thinking default",
  tier2Title: "Tier 2 · Fast Voice-LLM (Assist & Lotse)",
  tier2Body: "Only called for open chat, optional speech refinement, calendar readback, or Lotse setup help. Never blocks device commands.",
  guardActive: "No-Thinking Guard active",
  guardBypassed: "Thinking enabled (higher voice latency)",
  guardBypassWarning: "Reasoning tokens delay TTS first-word latency and can cause empty replies on Gemma/Qwen.",
  switchNoThinking: "Use Fast No-Thinking Default",
  presetsTitle: "Fast No-Thinking Voice presets",
  presetsHint: "1-click sets a fast voice model and keeps Thinking OFF:",
  probeRun: "Test Voice-LLM",
  probeRunning: "Probing latency…",
  probeHint: "Sends a tiny 1-word ping through the engine to measure voice latency and verify no-thinking safety.",
  gradeInstant: "Voice-Ready (Instant)",
  gradeFast: "Voice-Ready (Fast)",
  gradeSlow: "Slow for Voice",
  gradeError: "Probe failed",
  leakedThinkWarning: "Model emitted <think> tags despite no-thinking flag — Klar's stream guard stripped them before TTS.",
  reasoningTrapTitle: "Reasoning-content trap detected",
  reasoningTrapBody: "The model filled reasoning_content and left content empty. Turn Thinking OFF or pick a fast no-thinking model above.",
  replyPreview: "Reply",
  voiceDefaultBadge: "Voice Default: Off",
  thinkingCaution: "Thinking ON increases voice delay and may trigger empty replies on Gemma/Qwen.",
};

const DE: VoiceLlmCopy = {
  eyebrow: "NLU-FIRST VOICE-ARCHITEKTUR",
  title: "Deterministische Rust-NLU zuerst — schnelles No-Thinking-LLM nur bei Bedarf",
  subtitle: "Smart-Home-Befehle warten nie auf ein LLM. Ein kompaktes No-Thinking-Modell ergänzt Smalltalk, Wissen, Sprach-Veredelung und Lotse.",
  tier1Badge: "< 2 ms · 0 Tokens · offline",
  tier1Title: "Stufe 1 · Rust-NLU-Engine (Immer primär)",
  tier1Body: "Licht, Klima, Rollläden, Timer, Listen, Szenen, Sensoren & 67-Sprachen-Patterns laufen deterministisch komplett ohne LLM.",
  tier2Badge: "Optional · No-Thinking-Standard",
  tier2Title: "Stufe 2 · Fast Voice-LLM (Assist & Lotse)",
  tier2Body: "Wird nur für freies Gespräch, optionale Sprach-Veredelung, Kalender-Vorlesen oder Lotse aufgerufen. Blockiert nie Gerätebefehle.",
  guardActive: "No-Thinking-Schutz aktiv",
  guardBypassed: "Thinking aktiv (höhere Sprach-Latenz)",
  guardBypassWarning: "Reasoning-Tokens verzögern den TTS-Start und können bei Gemma/Qwen leere Antworten auslösen.",
  switchNoThinking: "Schnellen No-Thinking-Standard nutzen",
  presetsTitle: "Schnelle No-Thinking Voice-Presets",
  presetsHint: "1 Klick wählt ein schnelles Sprachmodell und hält Thinking AUS:",
  probeRun: "Voice-LLM testen",
  probeRunning: "Messe Latenz…",
  probeHint: "Sendet einen winzigen 1-Wort-Ping über die Engine, um Sprach-Latenz und No-Thinking-Sicherheit zu prüfen.",
  gradeInstant: "Voice-Ready (Sofort)",
  gradeFast: "Voice-Ready (Schnell)",
  gradeSlow: "Träge für Sprache",
  gradeError: "Test fehlgeschlagen",
  leakedThinkWarning: "Modell hat trotz No-Thinking-Flag <think>-Tags gesendet — Klars Stream-Guard hat sie vor TTS entfernt.",
  reasoningTrapTitle: "Reasoning-Content-Falle erkannt",
  reasoningTrapBody: "Das Modell hat nur reasoning_content gefüllt und content leer gelassen. Thinking ausschalten oder ein Fast-Preset oben wählen.",
  replyPreview: "Antwort",
  voiceDefaultBadge: "Voice-Standard: Aus",
  thinkingCaution: "Thinking EIN erhöht die Sprach-Latenz und kann bei Gemma/Qwen leere Antworten auslösen.",
};

export function voiceLlmCopy(locale?: string): VoiceLlmCopy {
  const code = (locale || (typeof document !== "undefined" ? document.documentElement.lang : "") || "en")
    .trim()
    .toLowerCase();
  return code.startsWith("de") ? DE : EN;
}
