import {
  BoxIcon,
  ChevronDownIcon,
  CpuIcon,
  GaugeIcon,
  LayersIcon,
  MicIcon,
  RefreshCwIcon,
  SaveIcon,
  ServerIcon,
  Settings2Icon,
  SparklesIcon,
  Volume2Icon,
  ZapIcon,
} from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { api } from "../../api";
import { dictionaries, matchLocale, type Messages } from "../../i18n";
import { sameJson, syncDraftWhenClean } from "../../lib/resourceStore";
import { LotseAutoConfigCard } from "../onboarding/LotseAutoConfigCard";
import { VoiceBenchmarkTtsCard } from "./VoiceBenchmarkTtsCard";
import { VoiceModelsCard } from "./VoiceModelsCard";
import { VoiceSttTrainerCard } from "./VoiceSttTrainerCard";
import { VoiceSystemSection } from "./VoiceSystemSection";
import {
  voiceApi,
  type EosMode,
  type SttAccelerator,
  type VoiceLogEntry,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

type VoiceSection = "overview" | "stt" | "tts" | "models" | "system";

const ACCEL_MODES: Array<{
  id: SttAccelerator;
  labelDe: string;
  labelEn: string;
  descDe: string;
  descEn: string;
}> = [
  { id: "auto", labelDe: "Auto", labelEn: "Auto", descDe: "Beste Hardware automatisch", descEn: "Best available device" },
  { id: "cpu", labelDe: "CPU", labelEn: "CPU", descDe: "INT8 / Q4 Multi-Core", descEn: "INT8 / Q4 multi-core" },
  { id: "gpu", labelDe: "GPU", labelEn: "GPU", descDe: "CUDA · ROCm · DirectML · Metal", descEn: "CUDA · ROCm · DirectML · Metal" },
  { id: "npu", labelDe: "NPU", labelEn: "NPU", descDe: "XDNA · OpenVINO · CoreML · QNN", descEn: "XDNA · OpenVINO · CoreML · QNN" },
  { id: "hybrid", labelDe: "Hybrid", labelEn: "Hybrid", descDe: "GPU/NPU + Low-Latency CPU", descEn: "GPU/NPU + low-latency CPU" },
];

export function VoiceEngine({
  status,
  logs,
  locale = "en",
  copy,
  msg,
  onRefresh,
}: {
  status: VoiceStatus;
  logs: VoiceLogEntry[];
  locale?: string;
  copy: VoiceCopy;
  msg?: Messages;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const m = msg ?? dictionaries[matchLocale(locale) || "en"] ?? dictionaries.en;
  const [section, setSection] = useState<VoiceSection>("overview");
  const [draft, setDraft] = useState<VoiceSettings>(status.settings);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [showPerEngineAccel, setShowPerEngineAccel] = useState(false);
  const [activeLlmModel, setActiveLlmModel] = useState<string | undefined>(undefined);

  // Sync automatically with fresh backend status whenever the operator has no unsaved local edits
  // (e.g. right after Lotse Auto-Config, Auto-Benchmark, Turbo Preset, or HA Sync).
  const form = syncDraftWhenClean(status.settings, draft, dirty);
  const isDirty = dirty && !sameJson(form, status.settings);
  const set = <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => {
    setDraft({ ...form, [k]: v });
    setDirty(true);
  };

  useEffect(() => {
    if (section !== "models") return;
    let alive = true;
    void api
      .llmEndpoint()
      .then((ep) => {
        if (alive) setActiveLlmModel(ep.configured && ep.provider === "local" ? ep.model : undefined);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [section, status]);

  const sttModels = status.models.filter((item) => item.role === "stt");
  const installedCount = status.models.filter((item) => item.present).length;
  const activeDownloads = status.models.filter((item) => item.progress?.downloading).length;
  const activeAccel: SttAccelerator = form.stt_accelerator || "auto";
  const hasCustomPerEngine =
    (form.stt_accelerator || "auto") !== (form.tts_accelerator || "auto") ||
    (form.stt_accelerator || "auto") !== (form.llm_accelerator || "auto");
  const hw = status.hardware;

  const savePatch = async (patch: Partial<VoiceSettings>) => {
    setSaving(true);
    try {
      const saved = await voiceApi.patchSettings(patch);
      setDraft(saved);
      setDirty(false);
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const save = async () => {
    const payload: Partial<VoiceSettings> = { ...form };
    delete payload.ha_token_set;
    delete payload.stt_upstream_api_key_set;
    delete payload.tts_api_key_set;
    if (!payload.ha_token?.trim()) delete payload.ha_token;
    if (!payload.stt_upstream_api_key?.trim()) delete payload.stt_upstream_api_key;
    if (!payload.tts_api_key?.trim()) delete payload.tts_api_key;
    await savePatch(payload);
  };

  const activateLocalSttModel = async (modelKey: string) => {
    await savePatch({ stt_upstream_mode: "local_onnx", local_stt_model: modelKey });
  };

  const activateLocalLlmModel = async (modelKey: string) => {
    try {
      await api.saveLlmEndpoint({
        provider: "local",
        base_url: "local://klar-rust",
        model: modelKey,
        configured: true,
        enable_thinking: false,
      });
      setActiveLlmModel(modelKey);
      toast.success(de ? `Klar Rust LLM aktiv: ${modelKey}` : `Klar Rust LLM active: ${modelKey}`);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const navItems: Array<{ id: VoiceSection; label: string; icon: typeof ZapIcon; count?: string }> = [
    { id: "overview", label: de ? "Übersicht" : "Overview", icon: ZapIcon },
    { id: "stt", label: de ? "Spracheingabe (STT)" : "Speech Input (STT)", icon: MicIcon },
    { id: "tts", label: de ? "Sprachausgabe (TTS)" : "Speech Output (TTS)", icon: Volume2Icon },
    {
      id: "models",
      label: de ? "Modelle" : "Models",
      icon: BoxIcon,
      count: activeDownloads > 0 ? `↓${activeDownloads}` : `${installedCount}/${status.models.length}`,
    },
    { id: "system", label: de ? "System & Logs" : "System & Logs", icon: Settings2Icon },
  ];

  return (
    <div className="flex flex-col gap-4">
      {/* Unified Single-Row Klar Voice Sub-Navigation & Save Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="klar-segmented" role="tablist" aria-label={de ? "Klar Voice Bereiche" : "Klar Voice sections"}>
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = section === item.id;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={active}
                className={active ? "is-active" : ""}
                onClick={() => setSection(item.id)}
              >
                <Icon className="size-3.5 shrink-0" />
                <span>{item.label}</span>
                {item.count ? <span className="voice-tab-count">{item.count}</span> : null}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {isDirty ? (
            <Badge variant="outline" className="border-amber-500/40 bg-amber-500/10 text-amber-400 text-[11px]">
              {de ? "Ungespeichert" : "Unsaved"}
            </Badge>
          ) : null}
          <Button type="button" size="sm" variant={isDirty ? "default" : "outline"} onClick={() => void save()} disabled={saving}>
            <SaveIcon className="size-3.5" />
            {copy.saveChanges}
          </Button>
        </div>
      </div>

      {/* TAB 1: Overview, Lotse Auto-Config, Hardware Acceleration & Auto-Benchmark */}
      {section === "overview" ? (
        <div className="flex flex-col gap-4">
          <LotseAutoConfigCard locale={locale} onApplied={() => onRefresh()} />

          <Card>
            <CardHeader className="pb-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <CardTitle className="flex items-center gap-2 text-base">
                    <ZapIcon className="size-4 text-primary" />
                    {de ? "Hardware-Beschleunigung (STT · TTS · Lokales LLM)" : "Hardware Acceleration (STT · TTS · Local LLM)"}
                  </CardTitle>
                  <CardDescription>
                    {de
                      ? "Wähle wie lokale ONNX- & Rust-Modelle auf CPU, GPU, NPU oder im Hybrid-Modus laufen."
                      : "Choose how local ONNX & Rust models execute across CPU, GPU, NPU, or Hybrid."}
                  </CardDescription>
                </div>
                {hw ? (
                  <Badge variant="outline" className="mono h-auto max-w-full whitespace-normal break-words py-0.5 text-left text-[11px] border-cyan-500/40 bg-cyan-500/10 text-cyan-300">
                    {hw.active_provider}
                  </Badge>
                ) : null}
              </div>
            </CardHeader>
            <CardContent className="flex flex-col gap-3">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-5">
                {ACCEL_MODES.map((mode) => {
                  const selected = !hasCustomPerEngine && activeAccel === mode.id;
                  return (
                    <button
                      key={mode.id}
                      type="button"
                      onClick={() => {
                        setDraft({
                          ...form,
                          stt_accelerator: mode.id,
                          tts_accelerator: mode.id,
                          llm_accelerator: mode.id,
                        });
                        setDirty(true);
                      }}
                      className={`flex flex-col items-start gap-1 rounded-xl border p-3 text-left transition ${
                        selected
                          ? "border-primary bg-primary/10 text-foreground shadow-sm"
                          : "border-border/70 bg-muted/15 text-muted-foreground hover:border-border hover:text-foreground"
                      }`}
                    >
                      <div className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                        {mode.id === "auto" ? (
                          <SparklesIcon className="size-3.5 text-primary" />
                        ) : mode.id === "hybrid" ? (
                          <LayersIcon className="size-3.5 text-cyan-400" />
                        ) : mode.id === "gpu" || mode.id === "npu" ? (
                          <GaugeIcon className="size-3.5 text-amber-400" />
                        ) : (
                          <CpuIcon className="size-3.5 text-emerald-400" />
                        )}
                        <span>{de ? mode.labelDe : mode.labelEn}</span>
                      </div>
                      <span className="text-[11px] leading-snug text-muted-foreground">{de ? mode.descDe : mode.descEn}</span>
                    </button>
                  );
                })}
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/60 bg-background/60 px-3 py-2 text-[11px] text-muted-foreground">
                <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
                  {hw ? (
                    <>
                      <span><strong className="text-foreground">CPU:</strong> {hw.cpu_cores} {de ? "Kerne" : "cores"} ({hw.arch})</span>
                      <span><strong className="text-foreground">GPU:</strong> {hw.detected_gpu || (de ? "Keine erkannt" : "None detected")}</span>
                      <span><strong className="text-foreground">NPU:</strong> {hw.detected_npu || (de ? "Keine erkannt" : "None detected")}</span>
                    </>
                  ) : null}
                </div>
                <button
                  type="button"
                  onClick={() => setShowPerEngineAccel((v) => !v)}
                  className="inline-flex items-center gap-1 whitespace-nowrap text-[11px] font-medium text-primary hover:underline shrink-0"
                >
                  <span>{de ? "Einzeln pro Engine" : "Per-engine override"}</span>
                  <ChevronDownIcon className={`size-3.5 transition-transform ${showPerEngineAccel || hasCustomPerEngine ? "rotate-180" : ""}`} />
                </button>
              </div>

              {showPerEngineAccel || hasCustomPerEngine ? (
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 text-xs pt-1">
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">STT Accelerator</span>
                    <select
                      className="voice-select rounded-md border border-input bg-background text-xs"
                      value={form.stt_accelerator || "auto"}
                      onChange={(e) => set("stt_accelerator", e.target.value as SttAccelerator)}
                    >
                      {ACCEL_MODES.map((opt) => (
                        <option key={opt.id} value={opt.id}>{de ? opt.labelDe : opt.labelEn}</option>
                      ))}
                    </select>
                  </label>
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">TTS Accelerator</span>
                    <select
                      className="voice-select rounded-md border border-input bg-background text-xs"
                      value={form.tts_accelerator || "auto"}
                      onChange={(e) => set("tts_accelerator", e.target.value as SttAccelerator)}
                    >
                      {ACCEL_MODES.map((opt) => (
                        <option key={opt.id} value={opt.id}>{de ? opt.labelDe : opt.labelEn}</option>
                      ))}
                    </select>
                  </label>
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">Local LLM Accelerator</span>
                    <select
                      className="voice-select rounded-md border border-input bg-background text-xs"
                      value={form.llm_accelerator || "auto"}
                      onChange={(e) => set("llm_accelerator", e.target.value as SttAccelerator)}
                    >
                      {ACCEL_MODES.map((opt) => (
                        <option key={opt.id} value={opt.id}>{de ? opt.labelDe : opt.labelEn}</option>
                      ))}
                    </select>
                  </label>
                </div>
              ) : null}
            </CardContent>
          </Card>

          <VoiceBenchmarkTtsCard status={status} form={form} setField={set} msg={m} de={de} mode="benchmark" onRefresh={onRefresh} />
        </div>
      ) : null}

      {/* TAB 2: Speech-to-Text (STT), EOS / DSP Tuning & Automatic STT Trainer */}
      {section === "stt" ? (
        <div className="flex flex-col gap-4">
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 items-start">
            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="flex items-center gap-2 text-base">
                  <ServerIcon className="size-4 text-primary" />
                  {copy.upstreamTitle}
                </CardTitle>
              </CardHeader>
              <CardContent className="flex flex-col gap-3 text-xs">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.upstreamMode}</span>
                  <select
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={form.stt_upstream_mode}
                    onChange={(e) => {
                      const nextMode = e.target.value as VoiceSettings["stt_upstream_mode"];
                      const next: VoiceSettings = { ...form, stt_upstream_mode: nextMode };
                      if (nextMode === "ha_stt" && !form.stt_upstream_ha_entity && status.ha.stt_entities?.length) {
                        next.stt_upstream_ha_entity = status.ha.stt_entities[0].entity_id;
                      }
                      setDraft(next);
                      setDirty(true);
                    }}
                  >
                    <option value="local_onnx">{de ? "Eingebautes Lokales ONNX STT (Whisper / Parakeet / Cohere)" : "Built-in Local ONNX STT (Whisper / Parakeet / Cohere)"}</option>
                    <option value="ha_stt">{de ? "Home Assistant STT-Entity (z. B. Cloud / Link)" : "Home Assistant STT Entity (e.g. Cloud / Link)"}</option>
                    <option value="openai_http">OpenAI-compatible HTTP (/v1/audio/transcriptions)</option>
                    <option value="audiocpp_live">audio.cpp Live HTTP Stream (Speculative)</option>
                    <option value="wyoming">Upstream Wyoming STT (TCP)</option>
                  </select>
                </label>

                {form.stt_upstream_mode === "local_onnx" ? (
                  <div className="flex flex-col gap-2 rounded-xl border border-primary/30 bg-primary/5 p-3">
                    <label className="voice-field flex flex-col gap-1">
                      <span className="text-muted-foreground font-medium">{de ? "Aktives lokales STT-Modell" : "Active local STT model"}</span>
                      <select
                        className="voice-select rounded-md border border-input bg-background text-xs"
                        value={form.local_stt_model || "whisper-small"}
                        onChange={(e) => set("local_stt_model", e.target.value)}
                      >
                        {sttModels.map((item) => (
                          <option key={item.key} value={item.key}>
                            {item.title} ({Math.round(item.approx_mb)} MB){item.present ? " ✓" : de ? " (Tab Modelle)" : " (Models tab)"}
                          </option>
                        ))}
                      </select>
                    </label>
                    <span className="text-[11px] text-muted-foreground">
                      {status.local_stt_ready
                        ? de ? "Modell ist lokal installiert und sofort einsatzbereit." : "Model is installed locally and ready."
                        : de ? "Lade das Modell im Tab „Modelle“ mit einem Klick herunter." : "Download the model in the Models tab."}
                    </span>
                  </div>
                ) : form.stt_upstream_mode === "ha_stt" ? (
                  <div className="flex flex-col gap-2 rounded-xl border border-primary/30 bg-primary/5 p-3">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-muted-foreground font-medium">{de ? "Home-Assistant-STT-Dienst" : "Home Assistant STT Engine"}</span>
                      <Button type="button" size="sm" variant="ghost" className="h-7 px-2 text-xs" onClick={() => void voiceApi.refreshHa().then(onRefresh).catch(() => undefined)}>
                        <RefreshCwIcon className="size-3.5" />
                        {de ? "Aktualisieren" : "Refresh"}
                      </Button>
                    </div>
                    {(status.ha.stt_entities?.length ?? 0) > 0 ? (
                      <select
                        aria-label={de ? "Home-Assistant-STT-Dienst" : "Home Assistant STT Engine"}
                        className="voice-select rounded-md border border-input bg-background text-xs"
                        value={form.stt_upstream_ha_entity || ""}
                        onChange={(e) => set("stt_upstream_ha_entity", e.target.value)}
                      >
                        <option value="">{de ? "STT-Entity auswählen…" : "Choose STT entity…"}</option>
                        {status.ha.stt_entities?.map((ent) => (
                          <option key={ent.entity_id} value={ent.entity_id}>{ent.name} ({ent.entity_id})</option>
                        ))}
                      </select>
                    ) : (
                      <Input placeholder="stt.home_assistant_cloud" value={form.stt_upstream_ha_entity || ""} onChange={(e) => set("stt_upstream_ha_entity", e.target.value)} />
                    )}
                  </div>
                ) : form.stt_upstream_mode === "wyoming" ? (
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <label className="voice-field flex flex-col gap-1">
                      <span className="text-muted-foreground font-medium">{copy.wyomingHost}</span>
                      <Input value={form.stt_upstream_wyoming_host} onChange={(e) => set("stt_upstream_wyoming_host", e.target.value)} />
                    </label>
                    <label className="voice-field flex flex-col gap-1">
                      <span className="text-muted-foreground font-medium">{copy.wyomingPort}</span>
                      <Input
                        type="number"
                        min="1"
                        max="65535"
                        value={form.stt_upstream_wyoming_port}
                        onChange={(e) => set("stt_upstream_wyoming_port", Math.max(1, Math.min(65535, Math.trunc(Number(e.target.value) || 10300))))}
                      />
                    </label>
                  </div>
                ) : (
                  <>
                    <label className="voice-field flex flex-col gap-1">
                      <span className="text-muted-foreground font-medium">{copy.upstreamUrl}</span>
                      <Input value={form.stt_upstream_url} onChange={(e) => set("stt_upstream_url", e.target.value)} />
                    </label>
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <label className="voice-field flex flex-col gap-1">
                        <span className="text-muted-foreground font-medium">{copy.upstreamModel}</span>
                        <Input value={form.stt_upstream_model} onChange={(e) => set("stt_upstream_model", e.target.value)} />
                      </label>
                      <label className="voice-field flex flex-col gap-1">
                        <span className="text-muted-foreground font-medium">{copy.upstreamApiKey}</span>
                        <Input
                          type="password"
                          placeholder={status.settings.stt_upstream_api_key_set ? copy.secretConfiguredPlaceholder : ""}
                          value={form.stt_upstream_api_key}
                          onChange={(e) => set("stt_upstream_api_key", e.target.value)}
                        />
                      </label>
                    </div>
                  </>
                )}

                <label data-checked={form.auto_asr_boost ? "true" : "false"} className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                  <span>{copy.autoAsrBoost}</span>
                  <Switch checked={form.auto_asr_boost} onCheckedChange={(v) => set("auto_asr_boost", v)} />
                </label>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.customPrompt}</span>
                  <Input value={form.stt_prompt} onChange={(e) => set("stt_prompt", e.target.value)} />
                </label>
              </CardContent>
            </Card>

            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="flex items-center gap-2 text-base">
                  <GaugeIcon className="size-4 text-primary" />
                  {de ? "Sprachende (EOS), Sprache & Audio-DSP" : "End-of-Speech (EOS), Language & Audio DSP"}
                </CardTitle>
              </CardHeader>
              <CardContent className="flex flex-col gap-3 text-xs">
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 items-end">
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">{copy.defaultLanguage}</span>
                    <Input value={form.default_language} onChange={(e) => set("default_language", e.target.value)} />
                  </label>
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">{copy.finishedSpeaking}</span>
                    <select
                      className="voice-select rounded-md border border-input bg-background text-xs"
                      value={form.finished_speaking}
                      onChange={(e) => set("finished_speaking", e.target.value as EosMode)}
                    >
                      <option value="turbo">{m.voiceEosTurbo}</option>
                      <option value="ultrafast">{m.voiceEosUltraFast}</option>
                      <option value="fast">{copy.eosFast}</option>
                      <option value="default">{copy.eosDefault}</option>
                      <option value="relaxed">{copy.eosRelaxed}</option>
                    </select>
                  </label>
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">{copy.trailingSilence}</span>
                    <Input
                      type="number"
                      step="0.05"
                      min="0"
                      max="1.5"
                      value={Number((form.trailing_silence_s ?? 0.15).toFixed(2))}
                      onChange={(e) => set("trailing_silence_s", Math.round(Math.max(0, Math.min(1.5, Number(e.target.value) || 0)) * 100) / 100)}
                    />
                  </label>
                </div>

                <div className="grid gap-2">
                  <label data-checked={form.take_short_answers ? "true" : "false"} className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                    <span>{copy.takeShortAnswers}</span>
                    <Switch checked={form.take_short_answers} onCheckedChange={(v) => set("take_short_answers", v)} />
                  </label>
                  <label data-checked={form.spectral_denoise ? "true" : "false"} className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                    <span>{copy.denoise}</span>
                    <Switch checked={form.spectral_denoise} onCheckedChange={(v) => set("spectral_denoise", v)} />
                  </label>
                  <label data-checked={form.voice_isolation ? "true" : "false"} className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                    <span>{copy.voxlockIsolation}</span>
                    <Switch checked={form.voice_isolation} onCheckedChange={(v) => set("voice_isolation", v)} />
                  </label>
                </div>
              </CardContent>
            </Card>
          </div>

          <VoiceSttTrainerCard status={status} form={form} setField={set} msg={m} de={de} onRefresh={onRefresh} />
        </div>
      ) : null}

      {/* TAB 3: Text-to-Speech (TTS), Configurable Answer LRU Cache & Voice Studio */}
      {section === "tts" ? (
        <VoiceBenchmarkTtsCard status={status} form={form} setField={set} msg={m} de={de} mode="tts" onRefresh={onRefresh} />
      ) : null}

      {/* TAB 4: Unified Local Model Manager (STT · TTS · Rust LLM · Core Pipeline) */}
      {section === "models" ? (
        <VoiceModelsCard
          models={status.models}
          activeSttModel={form.local_stt_model || "whisper-small"}
          sttIsLocal={form.stt_upstream_mode === "local_onnx"}
          activeTtsModel={
            form.tts_engine === "piper"
              ? form.tts_voice?.startsWith("piper-")
                ? form.tts_voice
                : form.tts_model || "piper-de-thorsten"
              : form.tts_kokoro_dir || "kokoro-german-martin"
          }
          ttsIsLocal={form.tts_engine === "kokoro" || form.tts_engine === "piper"}
          activeLlmModel={activeLlmModel}
          msg={m}
          de={de}
          copy={copy}
          onSelectSttModel={(key) => void activateLocalSttModel(key)}
          onSelectTtsModel={(key) =>
            void savePatch(
              key.startsWith("piper-")
                ? { tts_engine: "piper", tts_model: key, tts_voice: key }
                : {
                    tts_engine: "kokoro",
                    tts_model: "kokoro-82m-onnx",
                    tts_kokoro_dir: key,
                    tts_voice: key === "kokoro-v1-int8" ? "af_heart" : "martin",
                  },
            )
          }
          onSelectLlmModel={(key) => void activateLocalLlmModel(key)}
          onRefresh={onRefresh}
        />
      ) : null}

      {/* TAB 5: System, Home Assistant Bridge, Speaker Thresholds, Feedback & Live Logs */}
      {section === "system" ? (
        <VoiceSystemSection status={status} logs={logs} form={form} set={set} msg={m} de={de} copy={copy} />
      ) : null}
    </div>
  );
}
