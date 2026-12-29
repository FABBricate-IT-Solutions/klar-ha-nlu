import { useState } from "react";
import {
  ActivityIcon,
  AlertTriangleIcon,
  CheckCircle2Icon,
  CpuIcon,
  ShieldCheckIcon,
  SparklesIcon,
  ZapIcon,
} from "lucide-react";
import { api } from "../../api";
import {
  noThinkingGuardLabel,
  voicePresetsFor,
  type VoiceFastPreset,
} from "../../llmProviders";
import type { LlmProbeOutcome, LlmVoiceGrade } from "../../types";
import type { LlmForm } from "../../useLlmForm";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { voiceLlmCopy, type VoiceLlmCopy } from "./voiceLlmCopy";

function gradeLabel(copy: VoiceLlmCopy, grade: LlmVoiceGrade): string {
  switch (grade) {
    case "instant":
      return copy.gradeInstant;
    case "fast":
      return copy.gradeFast;
    case "slow":
      return copy.gradeSlow;
    case "error":
      return copy.gradeError;
    default: {
      const _never: never = grade;
      return _never;
    }
  }
}

export function VoiceLlmStudio({
  form,
  locale,
}: {
  form: LlmForm;
  locale?: string;
}) {
  const copy = voiceLlmCopy(locale);
  const isDe = (locale || "").toLowerCase().startsWith("de");
  const [probing, setProbing] = useState(false);
  const [probe, setProbe] = useState<LlmProbeOutcome | null>(null);
  const [probeError, setProbeError] = useState("");

  const presets = voicePresetsFor(form.provider);
  const guardLabel = noThinkingGuardLabel(form.provider);
  const canProbe = Boolean(form.baseUrl.trim() && form.model.trim() && !form.keyMissing);

  const applyPreset = (preset: VoiceFastPreset) => {
    form.pickProvider(preset.provider);
    if (preset.url && !form.baseUrl.trim()) {
      form.setUrl(preset.url);
    }
    form.setModel(preset.model);
    form.setThinking(false);
    setProbe(null);
    setProbeError("");
  };

  const runProbe = async () => {
    if (!canProbe || probing) return;
    setProbing(true);
    setProbeError("");
    try {
      const out = await api.llmProbe({
        base_url: form.baseUrl.trim(),
        ...(form.apiKey.trim() ? { api_key: form.apiKey.trim() } : {}),
        model: form.model.trim(),
        enable_thinking: form.thinking,
        provider: form.provider,
      });
      setProbe(out);
    } catch (err) {
      setProbe(null);
      setProbeError(err instanceof Error ? err.message : copy.gradeError);
    } finally {
      setProbing(false);
    }
  };

  return (
    <section className="klar-voice-studio" aria-label={copy.title}>
      <div className="klar-voice-head">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <span className="klar-voice-eyebrow">
              <ZapIcon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
              {copy.eyebrow}
            </span>
            <Badge variant={form.thinking ? "outline" : "default"} className="text-[11px]">
              {form.thinking ? copy.guardBypassed : copy.guardActive}
            </Badge>
          </div>
          <h2 className="text-base font-semibold tracking-tight m-0 mt-1">{copy.title}</h2>
          <p className="text-xs text-muted-foreground m-0 mt-0.5">{copy.subtitle}</p>
        </div>
      </div>

      {/* 2-Tier NLU-First Architecture Strip */}
      <div className="klar-voice-tiers">
        <div className="klar-voice-tier is-primary">
          <div className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-1.5 text-xs font-semibold">
              <CpuIcon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
              {copy.tier1Title}
            </span>
            <span className="chip text-[11px]">{copy.tier1Badge}</span>
          </div>
          <p className="text-xs text-muted-foreground m-0 mt-1">{copy.tier1Body}</p>
        </div>
        <div className="klar-voice-tier">
          <div className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-1.5 text-xs font-semibold">
              <SparklesIcon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
              {copy.tier2Title}
            </span>
            <span className="chip text-[11px]">{copy.tier2Badge}</span>
          </div>
          <p className="text-xs text-muted-foreground m-0 mt-1">{copy.tier2Body}</p>
        </div>
      </div>

      {/* Active No-Thinking Guard Strip */}
      <div className={`klar-voice-guard ${form.thinking ? "is-warn" : "is-safe"}`}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            {form.thinking ? (
              <AlertTriangleIcon className="size-4 text-amber-400 shrink-0" aria-hidden="true" />
            ) : (
              <ShieldCheckIcon className="size-4 text-emerald-400 shrink-0" aria-hidden="true" />
            )}
            <span className="text-xs font-medium">
              {form.thinking ? copy.guardBypassWarning : guardLabel}
            </span>
          </div>
          {form.thinking ? (
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => form.setThinking(false)}
            >
              {copy.switchNoThinking}
            </Button>
          ) : null}
        </div>
      </div>

      {/* Curated Fast Voice Presets */}
      <div className="klar-voice-presets">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <span className="text-xs font-semibold">{copy.presetsTitle}</span>
          <span className="text-[11px] text-muted-foreground">{copy.presetsHint}</span>
        </div>
        <div className="flex flex-wrap gap-1.5 mt-2">
          {presets.map((preset) => {
            const active = form.model.trim() === preset.model && !form.thinking;
            return (
              <button
                key={preset.id}
                type="button"
                className={`klar-voice-preset ${active ? "is-active" : ""}`}
                onClick={() => applyPreset(preset)}
                title={isDe ? preset.noteDe : preset.noteEn}
              >
                <span className="font-medium">{preset.label}</span>
                <span className="text-[10px] opacity-75">
                  {isDe ? preset.noteDe : preset.noteEn}
                </span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Live Voice-LLM Latency & No-Thinking Probe (explicit user click only) */}
      <div className="klar-voice-probe">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-xs text-muted-foreground">{copy.probeHint}</span>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={!canProbe || probing}
            onClick={() => void runProbe()}
          >
            <ActivityIcon className="size-3.5" aria-hidden="true" />
            {probing ? copy.probeRunning : copy.probeRun}
          </Button>
        </div>

        {probeError ? (
          <div className="klar-voice-probe-result is-error" role="status">
            <span className="font-medium">{copy.gradeError}:</span> {probeError}
          </div>
        ) : null}

        {probe ? (
          <div className={`klar-voice-probe-result is-${probe.voice_grade}`} role="status">
            <div className="flex flex-wrap items-center gap-2">
              {probe.ok ? (
                <CheckCircle2Icon className="size-4 text-emerald-400 shrink-0" aria-hidden="true" />
              ) : (
                <AlertTriangleIcon className="size-4 text-destructive shrink-0" aria-hidden="true" />
              )}
              <span className="font-semibold text-xs">{gradeLabel(copy, probe.voice_grade)}</span>
              <span className="chip mono text-[11px]">{probe.latency_ms} ms</span>
              <span className="chip text-[11px]">{probe.model}</span>
              {probe.reply_preview ? (
                <span className="text-xs text-muted-foreground">
                  {copy.replyPreview}: <code className="mono">{probe.reply_preview}</code>
                </span>
              ) : null}
            </div>
            {probe.leaked_think_tag ? (
              <p className="text-xs text-amber-400 m-0 mt-1.5">{copy.leakedThinkWarning}</p>
            ) : null}
            {probe.empty_reasoning_trap ? (
              <div className="mt-1.5">
                <p className="text-xs font-semibold text-destructive m-0">{copy.reasoningTrapTitle}</p>
                <p className="text-xs text-muted-foreground m-0 mt-0.5">{copy.reasoningTrapBody}</p>
              </div>
            ) : probe.error ? (
              <p className="text-xs text-destructive m-0 mt-1.5">{probe.error}</p>
            ) : null}
          </div>
        ) : null}
      </div>
    </section>
  );
}
