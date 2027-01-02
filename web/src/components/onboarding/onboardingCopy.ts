import type { OnboardingPatch } from "../../types";

export type OnboardingCopy = {
  assistantName: string;
  rustBadge: string;
  dualBadge: string;
  aiToggleAuto: string;
  aiToggleOffline: string;
  aiToggleLabel: string;
  rooms: string;
  devices: string;
  open: string;
  placeholder: string;
  send: string;
  appliedPrefix: string;
  thinking: string;
  tabChat: string;
  tabControls: string;
  subtitleOffline: string;
  subtitleDual: string;
};

const DE: OnboardingCopy = {
  assistantName: "Lotse Onboarding",
  rustBadge: "Rust-Interview · Offline",
  dualBadge: "Dual-Engine · Lotse KI + Rust",
  aiToggleAuto: "Auto (KI)",
  aiToggleOffline: "Rust Offline",
  aiToggleLabel: "Onboarding-Engine umschalten",
  rooms: "Räume",
  devices: "Geräte",
  open: "offen",
  placeholder: "z. B. „Deutsch, hell und Jarvis“ oder Frage stellen…",
  send: "Senden",
  appliedPrefix: "Übernommen",
  thinking: "Lotse denkt nach…",
  tabChat: "Lotse-Dialog",
  tabControls: "Einstellungen",
  subtitleOffline: "100 % deterministisch in Rust · kein LLM nötig",
  subtitleDual: "Sofort-Aktionen in Rust + freie Fragen über Lotse KI",
};

const EN: OnboardingCopy = {
  assistantName: "Lotse Onboarding",
  rustBadge: "Rust Deterministic · Offline",
  dualBadge: "Dual-Engine · Lotse AI + Rust",
  aiToggleAuto: "Auto (AI)",
  aiToggleOffline: "Rust Offline",
  aiToggleLabel: "Toggle onboarding engine",
  rooms: "rooms",
  devices: "devices",
  open: "open",
  placeholder: "e.g. “English, dark and Jarvis” or ask a question…",
  send: "Send",
  appliedPrefix: "Applied",
  thinking: "Lotse is thinking…",
  tabChat: "Lotse Chat",
  tabControls: "Controls",
  subtitleOffline: "100% deterministic in Rust · works offline without an LLM",
  subtitleDual: "Instant Rust patches + free-form answers via Lotse AI",
};

export function onboardingCopy(locale: string): OnboardingCopy {
  return locale.toLowerCase().startsWith("de") ? DE : EN;
}

export function stepSlug(step: number): string {
  switch (step) {
    case 0:
      return "language-theme";
    case 1:
      return "units-safety";
    case 2:
      return "voice-llm";
    case 3:
      return "klar-voice";
    case 4:
      return "personality";
    case 5:
      return "polish-mode";
    default:
      return "ready";
  }
}

export function isPatchEmpty(patch: OnboardingPatch): boolean {
  return (
    !patch.locale &&
    !patch.theme &&
    !patch.unit_system &&
    patch.confirm_risky_actions === undefined &&
    !patch.personality &&
    patch.quiet_ack === undefined &&
    patch.refine_speech === undefined &&
    !patch.mode &&
    !patch.llm_preset &&
    !patch.stt_mode &&
    !patch.local_stt_model &&
    !patch.stt_accelerator &&
    !patch.local_llm_model &&
    !patch.auto_profile &&
    !patch.apply_turbo
  );
}

export function describeOnboardingPatch(patch: OnboardingPatch, locale: string): string[] {
  const isDe = locale.toLowerCase().startsWith("de");
  const tags: string[] = [];
  if (patch.locale) tags.push(patch.locale.toUpperCase());
  if (patch.theme) {
    tags.push(patch.theme === "dark" ? (isDe ? "Dunkel" : "Dark") : isDe ? "Hell" : "Light");
  }
  if (patch.unit_system) {
    tags.push(patch.unit_system === "imperial" ? "°F Imperial" : "°C Metric");
  }
  if (patch.confirm_risky_actions !== undefined) {
    tags.push(
      patch.confirm_risky_actions
        ? isDe
          ? "Sicherheits-Rückfrage"
          : "Confirm risky"
        : isDe
          ? "Direkt ausführen"
          : "No risky confirm",
    );
  }
  if (patch.llm_preset) {
    tags.push(
      patch.llm_preset === "nlu_only"
        ? "NLU-Only"
        : patch.llm_preset === "local"
          ? `Klar Rust LLM${patch.local_llm_model ? `: ${patch.local_llm_model}` : ""}`
          : `LLM: ${patch.llm_preset}`,
    );
  }
  if (patch.auto_profile) {
    tags.push(`Lotse Auto-Setup: ${patch.auto_profile}`);
  }
  if (patch.apply_turbo) {
    tags.push("Turbo-Preset");
  }
  if (patch.local_stt_model) {
    tags.push(`STT: ${patch.local_stt_model}`);
  } else if (patch.stt_mode) {
    tags.push(patch.stt_mode === "local_onnx" ? "Lokales STT" : isDe ? "Externes STT" : "External STT");
  }
  if (patch.stt_accelerator) {
    tags.push(`Hardware: ${patch.stt_accelerator.toUpperCase()}`);
  }
  if (patch.personality) tags.push(patch.personality);
  if (patch.quiet_ack !== undefined) {
    tags.push(patch.quiet_ack ? (isDe ? "Leiser Ton" : "Quiet chime") : isDe ? "Immer sprechen" : "Always speak");
  }
  if (patch.refine_speech !== undefined) {
    tags.push(patch.refine_speech ? (isDe ? "Sprach-Feinschliff an" : "Refine on") : isDe ? "Sprach-Feinschliff aus" : "Refine off");
  }
  if (patch.mode) tags.push(patch.mode);
  return tags;
}
