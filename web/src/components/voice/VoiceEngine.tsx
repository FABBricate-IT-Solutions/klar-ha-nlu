import {
  CpuIcon,
  GaugeIcon,
  LayersIcon,
  RefreshCwIcon,
  SaveIcon,
  ServerIcon,
  SparklesIcon,
  TerminalIcon,
  Volume2Icon,
  ZapIcon,
} from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { dictionaries, matchLocale, type Messages } from "../../i18n";
import { VoiceBenchmarkTtsCard } from "./VoiceBenchmarkTtsCard";
import { VoiceModelsCard } from "./VoiceModelsCard";
import { VoiceSttTrainerCard } from "./VoiceSttTrainerCard";
import {
  formatVoiceTime,
  voiceApi,
  type EosMode,
  type RejectFeedbackMode,
  type SttAccelerator,
  type VoiceLogEntry,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

const ACCEL_MODES: Array<{
  id: SttAccelerator;
  labelDe: string;
  labelEn: string;
  descDe: string;
  descEn: string;
}> = [
  {
    id: "auto",
    labelDe: "Auto",
    labelEn: "Auto",
    descDe: "Beste Hardware automatisch",
    descEn: "Best available device",
  },
  {
    id: "cpu",
    labelDe: "CPU",
    labelEn: "CPU",
    descDe: "Optimiert INT8/Q4 Multi-Core",
    descEn: "Optimized INT8/Q4 multi-core",
  },
  {
    id: "gpu",
    labelDe: "GPU",
    labelEn: "GPU",
    descDe: "CUDA / ROCm / DirectML / Metal",
    descEn: "CUDA / ROCm / DirectML / Metal",
  },
  {
    id: "npu",
    labelDe: "NPU",
    labelEn: "NPU",
    descDe: "OpenVINO / CoreML ANE / QNN",
    descEn: "OpenVINO / CoreML ANE / QNN",
  },
  {
    id: "hybrid",
    labelDe: "Hybrid",
    labelEn: "Hybrid",
    descDe: "Encoder GPU/NPU + Decoder CPU",
    descEn: "Encoder GPU/NPU + Decoder CPU",
  },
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
  const [form, setForm] = useState<VoiceSettings>(status.settings);
  const [saving, setSaving] = useState(false);

  const isDirty = JSON.stringify(form) !== JSON.stringify(status.settings);
  const set = <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => setForm((prev) => ({ ...prev, [k]: v }));

  const isLightModel = form.speaker_model === "light";
  const recKey: "recognition_threshold_light" | "recognition_threshold_accurate" = isLightModel
    ? "recognition_threshold_light"
    : "recognition_threshold_accurate";
  const otherKey: "other_voice_threshold_light" | "other_voice_threshold_accurate" = isLightModel
    ? "other_voice_threshold_light"
    : "other_voice_threshold_accurate";

  const sttModels = status.models.filter((m) => m.role === "stt");
  const activeAccel: SttAccelerator = form.stt_accelerator || "auto";
  const hw = status.hardware;

  const savePatch = async (patch: Partial<VoiceSettings>) => {
    setSaving(true);
    try {
      const saved = await voiceApi.patchSettings(patch);
      setForm(saved);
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

  return (
    <div className="flex flex-col gap-5">
      {/* Inference Hardware Accelerator Card (Auto / CPU / GPU / NPU / Hybrid) */}
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <ZapIcon className="size-4 text-primary" />
                {de ? "STT & Voice Inferenz-Beschleunigung" : "STT & Voice Inference Acceleration"}
              </CardTitle>
              <CardDescription>
                {de
                  ? "Wähle wie lokale ONNX-STT-Modelle (Whisper, Parakeet, Cohere) auf deiner Hardware laufen."
                  : "Choose how local ONNX STT models (Whisper, Parakeet, Cohere) execute on your hardware."}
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
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-5">
            {ACCEL_MODES.map((m) => {
              const selected = activeAccel === m.id;
              return (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => set("stt_accelerator", m.id)}
                  className={`flex flex-col items-start gap-1 rounded-xl border p-3 text-left transition ${
                    selected
                      ? "border-primary bg-primary/10 text-foreground"
                      : "border-border/70 bg-muted/15 text-muted-foreground hover:border-border hover:text-foreground"
                  }`}
                >
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                    {m.id === "auto" ? (
                      <SparklesIcon className="size-3.5 text-primary" />
                    ) : m.id === "hybrid" ? (
                      <LayersIcon className="size-3.5 text-cyan-400" />
                    ) : m.id === "gpu" || m.id === "npu" ? (
                      <GaugeIcon className="size-3.5 text-amber-400" />
                    ) : (
                      <CpuIcon className="size-3.5 text-emerald-400" />
                    )}
                    <span>{de ? m.labelDe : m.labelEn}</span>
                  </div>
                  <span className="text-[11px] leading-snug text-muted-foreground">{de ? m.descDe : m.descEn}</span>
                </button>
              );
            })}
          </div>

          {hw ? (
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5 rounded-lg border border-border/60 bg-background/60 px-3 py-2 text-[11px] text-muted-foreground">
              <span>
                <strong className="text-foreground">CPU:</strong> {hw.cpu_cores} {de ? "Kerne" : "cores"} ({hw.arch})
              </span>
              <span>
                <strong className="text-foreground">GPU:</strong>{" "}
                {hw.detected_gpu || (de ? "Keine erkannt" : "None detected")}
              </span>
              <span>
                <strong className="text-foreground">NPU:</strong>{" "}
                {hw.detected_npu || (de ? "Keine erkannt" : "None detected")}
              </span>
              {hw.hybrid_plan ? (
                <span className="mono text-cyan-300">{hw.hybrid_plan}</span>
              ) : null}
            </div>
          ) : null}
        </CardContent>
      </Card>

      {/* Auto-Benchmark (GPU/NPU/CPU) + Unified Rust TTS Engine */}
      <VoiceBenchmarkTtsCard status={status} form={form} setField={set} msg={m} de={de} onRefresh={onRefresh} />

      {/* Automatic STT Trainer & Full-Command Boost Verification */}
      <VoiceSttTrainerCard status={status} form={form} setField={set} msg={m} de={de} onRefresh={onRefresh} />

      {/* Model Catalog (Local STT + Core Voice Pipeline) */}
      <VoiceModelsCard
        models={status.models}
        activeSttModel={form.local_stt_model || "whisper-small"}
        sttIsLocal={form.stt_upstream_mode === "local_onnx"}
        de={de}
        copy={copy}
        onSelectSttModel={(key) => void activateLocalSttModel(key)}
        onRefresh={onRefresh}
      />

      {/* Upstream STT & HA Bridge + Audio/DSP Tuning */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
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
                  set("stt_upstream_mode", nextMode);
                  if (nextMode === "ha_stt" && !form.stt_upstream_ha_entity && status.ha.stt_entities?.length) {
                    set("stt_upstream_ha_entity", status.ha.stt_entities[0].entity_id);
                  }
                }}
              >
                <option value="local_onnx">
                  {de
                    ? "Eingebautes Lokales ONNX STT (Whisper / Parakeet / Cohere)"
                    : "Built-in Local ONNX STT (Whisper / Parakeet / Cohere)"}
                </option>
                <option value="ha_stt">
                  {de
                    ? "Home Assistant STT-Entity (z. B. Home Assistant Link / Cloud)"
                    : "Home Assistant STT Entity (e.g. Home Assistant Link / Cloud)"}
                </option>
                <option value="openai_http">OpenAI-compatible HTTP (/v1/audio/transcriptions)</option>
                <option value="audiocpp_live">audio.cpp Live HTTP Stream (Voxtral Realtime)</option>
                <option value="wyoming">Upstream Wyoming STT (TCP)</option>
              </select>
            </label>

            {form.stt_upstream_mode === "local_onnx" ? (
              <div className="flex flex-col gap-2.5 rounded-xl border border-primary/30 bg-primary/5 p-3">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">
                    {de ? "Aktives lokales STT-Modell" : "Active local STT model"}
                  </span>
                  <select
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={form.local_stt_model || "whisper-small"}
                    onChange={(e) => set("local_stt_model", e.target.value)}
                  >
                    {sttModels.map((m) => (
                      <option key={m.key} value={m.key}>
                        {m.title} ({Math.round(m.approx_mb)} MB){m.present ? " ✓" : de ? " (Download oben)" : " (download above)"}
                      </option>
                    ))}
                  </select>
                </label>
                <span className="text-[11px] text-muted-foreground">
                  {status.local_stt_ready
                    ? de
                      ? "Modell ist lokal installiert und sofort einsatzbereit."
                      : "Model is installed locally and ready to transcribe."
                    : de
                      ? "Lade das gewählte Modell oben mit einem Klick herunter."
                      : "Download the selected model above with one click."}
                </span>
              </div>
            ) : form.stt_upstream_mode === "ha_stt" ? (
              <div className="flex flex-col gap-2.5 rounded-xl border border-primary/30 bg-primary/5 p-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-muted-foreground font-medium">
                    {de ? "Home-Assistant-STT-Dienst" : "Home Assistant STT Engine"}
                  </span>
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    className="h-7 px-2 text-xs"
                    onClick={() => void voiceApi.refreshHa().then(onRefresh).catch(() => undefined)}
                  >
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
                      <option key={ent.entity_id} value={ent.entity_id}>
                        {ent.name} ({ent.entity_id})
                      </option>
                    ))}
                    {form.stt_upstream_ha_entity &&
                    !status.ha.stt_entities?.some((ent) => ent.entity_id === form.stt_upstream_ha_entity) ? (
                      <option value={form.stt_upstream_ha_entity}>{form.stt_upstream_ha_entity}</option>
                    ) : null}
                  </select>
                ) : (
                  <Input
                    aria-label={de ? "Home-Assistant-STT-Dienst" : "Home Assistant STT Engine"}
                    placeholder="stt.home_assistant_cloud"
                    value={form.stt_upstream_ha_entity || ""}
                    onChange={(e) => set("stt_upstream_ha_entity", e.target.value)}
                  />
                )}
                <span className="text-[11px] text-muted-foreground">
                  {status.ha.connected
                    ? de
                      ? "Klar Voice führt Sprecher-Erkennung, VoxLock-Isolation & Trimming lokal aus und sendet das bereinigte Audio an den gewählten Home-Assistant-STT-Dienst (z. B. Home Assistant Link)."
                      : "Klar Voice runs speaker identification, VoxLock isolation & trimming locally, then forwards cleaned audio to the selected Home Assistant STT entity (e.g. Home Assistant Link)."
                    : de
                      ? "Verbinde zuerst die Home-Assistant-Bridge unten (URL & Token), damit deine HA-STT-Dienste erkannt und aufgerufen werden können."
                      : "Connect the Home Assistant Bridge below (URL & token) first so your HA STT entities can be discovered and called."}
                </span>
              </div>
            ) : form.stt_upstream_mode === "wyoming" ? (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.wyomingHost}</span>
                  <Input
                    value={form.stt_upstream_wyoming_host}
                    onChange={(e) => set("stt_upstream_wyoming_host", e.target.value)}
                  />
                </label>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.wyomingPort}</span>
                  <Input
                    type="number"
                    min="1"
                    max="65535"
                    value={form.stt_upstream_wyoming_port}
                    onChange={(e) =>
                      set("stt_upstream_wyoming_port", Math.max(1, Math.min(65535, Math.trunc(Number(e.target.value) || 10300))))
                    }
                  />
                </label>
              </div>
            ) : (
              <>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.upstreamUrl}</span>
                  <Input
                    value={form.stt_upstream_url}
                    onChange={(e) => set("stt_upstream_url", e.target.value)}
                  />
                </label>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground font-medium">{copy.upstreamModel}</span>
                    <Input
                      value={form.stt_upstream_model}
                      onChange={(e) => set("stt_upstream_model", e.target.value)}
                    />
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

            <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
              <span>{copy.autoAsrBoost}</span>
              <Switch checked={form.auto_asr_boost} onCheckedChange={(v) => set("auto_asr_boost", v)} />
            </label>

            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{copy.customPrompt}</span>
              <Input value={form.stt_prompt} onChange={(e) => set("stt_prompt", e.target.value)} />
            </label>

            {/* HA Bridge */}
            <div className="mt-1 border-t border-border/60 pt-3 flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <span className="text-sm font-medium">{copy.haBridgeTitle}</span>
                <Badge
                  variant="outline"
                  className={
                    status.ha.connected
                      ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[11px]"
                      : "text-[11px] text-muted-foreground"
                  }
                >
                  {status.ha.connected ? copy.connected : copy.disconnected}
                </Badge>
              </div>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.haUrl}</span>
                  <Input value={form.ha_url} onChange={(e) => set("ha_url", e.target.value)} />
                </label>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.haToken}</span>
                  <Input
                    type="password"
                    placeholder={status.settings.ha_token_set ? copy.secretConfiguredPlaceholder : ""}
                    value={form.ha_token}
                    onChange={(e) => set("ha_token", e.target.value)}
                  />
                </label>
              </div>
              <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                <span>{copy.publishHaSensors}</span>
                <Switch checked={form.publish_ha_sensors} onCheckedChange={(v) => set("publish_ha_sensors", v)} />
              </label>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base">
              <GaugeIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
              {copy.tuningTitle}
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-3.5 text-xs">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.speakerModel}</span>
                <select
                  className="voice-select rounded-md border border-input bg-background text-xs"
                  value={form.speaker_model}
                  onChange={(e) => set("speaker_model", e.target.value)}
                >
                  <option value="auto">Auto (best installed)</option>
                  <option value="accurate">ReDimNet2 B3 (Accurate)</option>
                  <option value="light">ReDimNet2 B1 (Light)</option>
                </select>
              </label>
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.defaultLanguage}</span>
                <Input
                  value={form.default_language}
                  onChange={(e) => set("default_language", e.target.value)}
                />
              </label>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.finishedSpeaking}</span>
                <select
                  className="voice-select rounded-md border border-input bg-background text-xs"
                  value={form.finished_speaking}
                  onChange={(e) => set("finished_speaking", e.target.value as EosMode)}
                >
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
                  value={form.trailing_silence_s}
                  onChange={(e) => set("trailing_silence_s", Math.max(0, Math.min(1.5, Number(e.target.value) || 0)))}
                />
              </label>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="voice-field flex flex-col gap-1.5 rounded-lg border border-border/60 bg-muted/10 p-2.5">
                <div className="flex items-center justify-between gap-2">
                  <label htmlFor="voice-engine-rec-thr" className="text-muted-foreground font-medium">
                    {copy.recThresholdLabel}
                  </label>
                  <div className="flex items-center gap-1.5">
                    <span className="mono text-[11px] text-primary font-semibold">≥ {Math.round(form[recKey] * 100)}%</span>
                    <Input
                      id="voice-engine-rec-thr"
                      type="number"
                      step="0.01"
                      min="0.1"
                      max="0.95"
                      className="h-7 w-20 px-2 text-xs mono"
                      value={form[recKey]}
                      onChange={(e) => {
                        const n = Number(e.target.value);
                        if (Number.isFinite(n)) set(recKey, Math.max(0.1, Math.min(0.95, Math.round(n * 100) / 100)));
                      }}
                    />
                  </div>
                </div>
                <input
                  type="range"
                  aria-label={copy.recThresholdLabel}
                  min={0.1}
                  max={0.95}
                  step={0.01}
                  value={form[recKey]}
                  onChange={(e) => set(recKey, Math.round(Number(e.target.value) * 100) / 100)}
                />
              </div>
              <div className="voice-field flex flex-col gap-1.5 rounded-lg border border-border/60 bg-muted/10 p-2.5">
                <div className="flex items-center justify-between gap-2">
                  <label htmlFor="voice-engine-other-thr" className="text-muted-foreground font-medium">
                    {copy.otherThresholdLabel}
                  </label>
                  <div className="flex items-center gap-1.5">
                    <span className="mono text-[11px] text-muted-foreground font-semibold">&lt; {Math.round(form[otherKey] * 100)}%</span>
                    <Input
                      id="voice-engine-other-thr"
                      type="number"
                      step="0.01"
                      min="0.05"
                      max="0.85"
                      className="h-7 w-20 px-2 text-xs mono"
                      value={form[otherKey]}
                      onChange={(e) => {
                        const n = Number(e.target.value);
                        if (Number.isFinite(n)) set(otherKey, Math.max(0.05, Math.min(0.85, Math.round(n * 100) / 100)));
                      }}
                    />
                  </div>
                </div>
                <input
                  type="range"
                  aria-label={copy.otherThresholdLabel}
                  min={0.05}
                  max={0.85}
                  step={0.01}
                  value={form[otherKey]}
                  onChange={(e) => set(otherKey, Math.round(Number(e.target.value) * 100) / 100)}
                />
              </div>
            </div>
            <p className="text-[11px] text-muted-foreground -mt-1.5 m-0">{copy.thresholdHint}</p>

            <label className="voice-field flex flex-col gap-1 sm:max-w-[220px]">
              <span className="text-muted-foreground font-medium">{copy.maxSessionLabel}</span>
              <Input
                type="number"
                step="1"
                min="5"
                max="120"
                value={form.max_session_s}
                onChange={(e) => set("max_session_s", Math.max(5, Math.min(120, Number(e.target.value) || 30)))}
              />
            </label>

            <div className="grid gap-2">
              <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                <span>{copy.takeShortAnswers}</span>
                <Switch checked={form.take_short_answers} onCheckedChange={(v) => set("take_short_answers", v)} />
              </label>
              <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                <span>{copy.denoise}</span>
                <Switch checked={form.spectral_denoise} onCheckedChange={(v) => set("spectral_denoise", v)} />
              </label>
              <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer">
                <span>{copy.voxlockIsolation}</span>
                <Switch checked={form.voice_isolation} onCheckedChange={(v) => set("voice_isolation", v)} />
              </label>
            </div>

            <div className="mt-1 border-t border-border/60 pt-3 flex flex-col gap-3">
              <span className="text-sm font-medium flex items-center gap-1.5">
                <Volume2Icon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
                {copy.rejectFeedbackTitle}
              </span>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="voice-field flex flex-col gap-1">
                  <div className="flex items-center justify-between gap-2">
                    <label htmlFor="voice-reject-feedback" className="text-muted-foreground font-medium">
                      {copy.rejectFeedbackVoice}
                    </label>
                    <button
                      type="button"
                      onClick={() => void new Audio(voiceApi.soundUrl("reject.wav")).play().catch(() => {})}
                      className="inline-flex items-center gap-1 text-[11px] text-primary hover:underline"
                    >
                      <Volume2Icon className="size-3" />
                      {copy.previewSound}
                    </button>
                  </div>
                  <select
                    id="voice-reject-feedback"
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={form.reject_feedback ?? "off"}
                    onChange={(e) => set("reject_feedback", e.target.value as RejectFeedbackMode)}
                  >
                    <option value="off">{copy.rejectFeedbackOff}</option>
                    <option value="sound">{copy.rejectFeedbackSound}</option>
                    <option value="speech">{copy.rejectFeedbackSpeech}</option>
                  </select>
                </div>
                <div className="voice-field flex flex-col gap-1">
                  <div className="flex items-center justify-between gap-2">
                    <label htmlFor="voice-authz-reject-feedback" className="text-muted-foreground font-medium">
                      {copy.rejectFeedbackAuthz}
                    </label>
                    <button
                      type="button"
                      onClick={() => void new Audio(voiceApi.soundUrl("authz_denied.wav")).play().catch(() => {})}
                      className="inline-flex items-center gap-1 text-[11px] text-primary hover:underline"
                    >
                      <Volume2Icon className="size-3" />
                      {copy.previewSound}
                    </button>
                  </div>
                  <select
                    id="voice-authz-reject-feedback"
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={form.authz_reject_feedback ?? "off"}
                    onChange={(e) => set("authz_reject_feedback", e.target.value as RejectFeedbackMode)}
                  >
                    <option value="off">{copy.rejectFeedbackOff}</option>
                    <option value="sound">{copy.rejectFeedbackSound}</option>
                    <option value="speech">{copy.rejectFeedbackSpeech}</option>
                  </select>
                </div>
              </div>
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.rejectSoundUrl}</span>
                <Input
                  placeholder={de ? "Leer = eingebauter Klar-Ton" : "Blank = built-in Klar tone"}
                  value={form.reject_sound_url ?? ""}
                  onChange={(e) => set("reject_sound_url", e.target.value)}
                />
              </label>
            </div>

            <div className="mt-1 border-t border-border/60 pt-3 flex flex-col gap-3">
              <span className="text-sm font-medium">
                {de ? "Aufbewahrung & automatische Bereinigung" : "Retention & automatic cleanup"}
              </span>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">
                    {de ? "Aufbewahrungsdauer (Tage)" : "Retention duration (days)"}
                  </span>
                  <Input
                    type="number"
                    min="0"
                    max="3650"
                    value={form.session_retention_days ?? 14}
                    onChange={(e) =>
                      set("session_retention_days", Math.max(0, Math.min(3650, Math.trunc(Number(e.target.value) || 0))))
                    }
                  />
                  <span className="text-[11px] text-muted-foreground">
                    {de ? "0 = unbegrenzt (Standard: 14 Tage)" : "0 = unlimited (default: 14 days)"}
                  </span>
                </label>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">
                    {de ? "Max. gespeicherte Sessions" : "Max stored sessions"}
                  </span>
                  <Input
                    type="number"
                    min="0"
                    max="2000"
                    value={form.max_stored_sessions ?? 200}
                    onChange={(e) =>
                      set("max_stored_sessions", Math.max(0, Math.min(2000, Math.trunc(Number(e.target.value) || 0))))
                    }
                  />
                  <span className="text-[11px] text-muted-foreground">
                    {de ? "0 = keine Aufnahmen speichern (Standard: 200)" : "0 = disable recording (default: 200)"}
                  </span>
                </label>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2 pt-2">
              <Button type="button" onClick={() => void save()} disabled={saving}>
                <SaveIcon className="size-4" />
                {copy.saveChanges}
              </Button>
              {isDirty ? (
                <Badge variant="outline" className="border-amber-500/40 bg-amber-500/10 text-amber-400 text-[11px]">
                  {de ? "Ungespeichert" : "Unsaved"}
                </Badge>
              ) : null}
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Diagnostic Voice Engine Logs */}
      <Card>
        <CardHeader className="pb-2">
          <div className="flex items-center justify-between gap-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <TerminalIcon className="size-4 text-primary" />
              {copy.logsTitle}
            </CardTitle>
            <span className="mono text-[11px] text-muted-foreground">
              {logs.length} {copy.entriesLabel}
            </span>
          </div>
        </CardHeader>
        <CardContent>
          <div className="max-h-72 overflow-y-auto rounded-xl border border-border/70 bg-background/85 p-3 mono text-[11px] leading-relaxed">
            {logs.length === 0 ? (
              <span className="text-muted-foreground">—</span>
            ) : (
              logs.slice(-60).map((entry, idx) => {
                const scope = entry.target || entry.source || "voice";
                const level = (entry.level || "info").toLowerCase();
                return (
                  <div key={`${entry.ts ?? entry.ts_ms ?? idx}-${idx}`} className="flex items-baseline gap-2 py-0.5">
                    <span className="text-muted-foreground/75 shrink-0">{formatVoiceTime(entry.ts, entry.ts_ms)}</span>
                    <span className={`shrink-0 rounded px-1.5 py-px text-[10px] ${logScopeTone(level)}`}>
                      [{scope}]
                    </span>
                    <span className={level === "error" ? "text-rose-400" : level === "warn" ? "text-amber-300" : "text-foreground/90"}>
                      {entry.message}
                    </span>
                  </div>
                );
              })
            )}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

function logScopeTone(level: string): string {
  if (level === "error") return "bg-rose-500/15 text-rose-400";
  if (level === "warn") return "bg-amber-500/15 text-amber-300";
  return "bg-muted text-muted-foreground";
}
