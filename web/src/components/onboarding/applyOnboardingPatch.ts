import type { Locale, OnboardingPatch, Settings, Theme } from "../../types";
import type { LlmForm } from "../../useLlmForm";

export type ApplyOnboardingArgs = {
  patch: OnboardingPatch;
  draft: Settings;
  llm: LlmForm;
  onLocale: (locale: Locale) => void;
  onTheme: (theme: Theme) => void;
};

export type ApplyOnboardingResult = {
  nextDraft: Settings;
  settingsChanged: boolean;
  llmPresetApplied: boolean;
};

/**
 * Applies a structured patch from `POST /api/v2/onboarding/interview` onto the wizard's
 * live draft, locale, theme and Fast Voice-LLM form (always defaulting thinking off).
 */
export function applyOnboardingPatch({
  patch,
  draft,
  llm,
  onLocale,
  onTheme,
}: ApplyOnboardingArgs): ApplyOnboardingResult {
  let nextDraft = draft;
  let settingsChanged = false;
  let llmPresetApplied = false;

  if (patch.locale) {
    onLocale(patch.locale);
    const langs = draft.languages.includes(patch.locale)
      ? [patch.locale, ...draft.languages.filter((code) => code !== patch.locale)]
      : [patch.locale, ...draft.languages];
    nextDraft = { ...nextDraft, languages: langs, default_language: patch.locale };
    settingsChanged = true;
  }

  if (patch.theme) {
    onTheme(patch.theme);
  }

  if (patch.unit_system) {
    nextDraft = { ...nextDraft, unit_system: patch.unit_system };
    settingsChanged = true;
  }

  if (patch.confirm_risky_actions !== undefined) {
    nextDraft = { ...nextDraft, confirm_risky_actions: patch.confirm_risky_actions };
    settingsChanged = true;
  }

  if (patch.personality) {
    nextDraft = { ...nextDraft, personality: patch.personality };
    settingsChanged = true;
  }

  if (patch.quiet_ack !== undefined) {
    nextDraft = { ...nextDraft, quiet_ack: patch.quiet_ack };
    settingsChanged = true;
  }

  if (patch.refine_speech !== undefined) {
    nextDraft = {
      ...nextDraft,
      refine_speech: patch.refine_speech,
      refine_bands: patch.refine_speech ? ["status"] : [],
    };
    settingsChanged = true;
  }

  if (patch.mode) {
    nextDraft = { ...nextDraft, mode: patch.mode };
    settingsChanged = true;
  }

  if (patch.llm_preset && patch.llm_preset !== "nlu_only") {
    llm.pickProvider(patch.llm_preset);
    if (patch.llm_preset === "local") {
      llm.setUrl("local://klar-rust");
      if (patch.local_llm_model) llm.setModel(patch.local_llm_model);
    }
    llm.setThinking(false);
    llmPresetApplied = true;
  }

  return { nextDraft, settingsChanged, llmPresetApplied };
}
