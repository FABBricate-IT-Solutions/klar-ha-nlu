import {
  AlertCircleIcon,
  CheckCircle2Icon,
  ClockIcon,
  CpuIcon,
  DownloadIcon,
  HardDriveIcon,
  Loader2Icon,
  RefreshCwIcon,
  SaveIcon,
  ServerIcon,
  ShieldCheckIcon,
  TerminalIcon,
  Trash2Icon,
  UploadIcon,
} from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  formatBytesMb,
  formatEtaSeconds,
  formatTransferSpeed,
  formatVoiceTime,
  voiceApi,
  type VoiceLogEntry,
  type VoiceModelStatus,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

type UploadState = { loaded: number; total: number };

export function VoiceEngine({
  status,
  logs,
  locale = "en",
  copy,
  onRefresh,
}: {
  status: VoiceStatus;
  logs: VoiceLogEntry[];
  locale?: string;
  copy: VoiceCopy;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [form, setForm] = useState<VoiceSettings>(status.settings);
  const [saving, setSaving] = useState(false);
  const [uploads, setUploads] = useState<Record<string, UploadState>>({});
  const [startingAll, setStartingAll] = useState(false);

  const isDirty = JSON.stringify(form) !== JSON.stringify(status.settings);
  const set = <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => setForm((prev) => ({ ...prev, [k]: v }));

  const save = async () => {
    setSaving(true);
    try {
      await voiceApi.patchSettings(form);
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const download = async (key: string) => {
    try {
      await voiceApi.downloadModel(key);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const downloadAll = async () => {
    setStartingAll(true);
    try {
      await voiceApi.downloadAllModels();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setStartingAll(false);
    }
  };

  const upload = async (key: string, file: File | undefined) => {
    if (!file) return;
    setUploads((prev) => ({ ...prev, [key]: { loaded: 0, total: file.size } }));
    try {
      await voiceApi.uploadModelWithProgress(key, file, (loaded, total) => {
        setUploads((prev) => ({ ...prev, [key]: { loaded, total } }));
      });
      toast.success(copy.installed);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setUploads((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
    }
  };

  const remove = async (key: string) => {
    try {
      await voiceApi.deleteModel(key);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const readyCount = status.models.filter((m) => m.present).length;
  const totalDiskBytes = status.models.reduce((sum, m) => sum + (m.present ? m.size_bytes : 0), 0);
  const readinessPct = status.models.length > 0 ? Math.round((readyCount / status.models.length) * 100) : 0;
  const activeDownloads = status.models.filter((m) => m.progress?.downloading);
  const downloadableMissing = status.models.filter((m) => !m.present && m.downloadable && !m.progress?.downloading);

  return (
    <div className="flex flex-col gap-5">
      {/* ONNX Models */}
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <CpuIcon className="size-4 text-primary" />
                {copy.modelsTitle}
                <Badge variant="outline" className="mono text-[11px]">
                  {readyCount}/{status.models.length}
                </Badge>
                {totalDiskBytes > 0 ? (
                  <span className="mono text-xs font-normal text-muted-foreground">
                    · {formatBytesMb(totalDiskBytes)}
                  </span>
                ) : null}
              </CardTitle>
              <CardDescription>{copy.modelsSubtitle}</CardDescription>
            </div>
            {downloadableMissing.length > 0 ? (
              <Button
                type="button"
                size="sm"
                onClick={() => void downloadAll()}
                disabled={startingAll || activeDownloads.length > 0}
              >
                {startingAll || activeDownloads.length > 0 ? (
                  <Loader2Icon className="size-4 animate-spin" />
                ) : (
                  <DownloadIcon className="size-4" />
                )}
                {copy.downloadAvailable} ({downloadableMissing.length})
              </Button>
            ) : null}
          </div>

          {/* Aggregate Readiness Progress Bar */}
          <div className="mt-3 flex flex-col gap-1.5">
            <div className="flex items-center justify-between text-[11px] text-muted-foreground">
              <span>
                {activeDownloads.length > 0
                  ? de
                    ? `${activeDownloads.length} Download${activeDownloads.length > 1 ? "s" : ""} aktiv…`
                    : `${activeDownloads.length} download${activeDownloads.length > 1 ? "s" : ""} active…`
                  : readyCount === status.models.length
                    ? de
                      ? "Alle ONNX-Sprachmodelle installiert & bereit"
                      : "All ONNX voice models installed & ready"
                    : de
                      ? `${readyCount} von ${status.models.length} Modellen bereit`
                      : `${readyCount} of ${status.models.length} models ready`}
              </span>
              <span className="mono font-medium text-foreground">{readinessPct}%</span>
            </div>
            <div className="voice-progress-track is-slim">
              <div
                className={`voice-progress-fill ${readyCount === status.models.length ? "is-verifying" : ""}`}
                style={{ width: `${readinessPct}%` }}
              />
            </div>
          </div>
        </CardHeader>

        <CardContent className="grid gap-3 md:grid-cols-2">
          {status.models.map((m) => (
            <ModelCard
              key={m.key}
              model={m}
              uploadState={uploads[m.key]}
              de={de}
              copy={copy}
              onDownload={() => void download(m.key)}
              onUpload={(file) => void upload(m.key, file)}
              onRemove={() => void remove(m.key)}
            />
          ))}
        </CardContent>
      </Card>

      {/* Upstream STT & HA Bridge + Audio/DSP Tuning */}
      <div className="grid gap-4 lg:grid-cols-2">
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
                onChange={(e) => set("stt_upstream_mode", e.target.value as VoiceSettings["stt_upstream_mode"])}
              >
                <option value="openai_http">OpenAI-compatible HTTP (/v1/audio/transcriptions)</option>
                <option value="audiocpp_live">audio.cpp Live WebSocket (Voxtral Realtime)</option>
                <option value="wyoming">Upstream Wyoming STT (TCP)</option>
              </select>
            </label>

            {form.stt_upstream_mode === "wyoming" ? (
              <div className="grid gap-3 sm:grid-cols-2">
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
                    value={form.stt_upstream_wyoming_port}
                    onChange={(e) => set("stt_upstream_wyoming_port", Number(e.target.value))}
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
                <div className="grid gap-3 sm:grid-cols-2">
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
              <div className="grid gap-3 sm:grid-cols-2">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.haUrl}</span>
                  <Input value={form.ha_url} onChange={(e) => set("ha_url", e.target.value)} />
                </label>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.haToken}</span>
                  <Input
                    type="password"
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
            <CardTitle className="text-base">{copy.tuningTitle}</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-3.5 text-xs">
            <div className="grid gap-3 sm:grid-cols-2">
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

            <div className="grid gap-3 sm:grid-cols-2">
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.finishedSpeaking}</span>
                <select
                  className="voice-select rounded-md border border-input bg-background text-xs"
                  value={form.finished_speaking}
                  onChange={(e) => set("finished_speaking", e.target.value as "default" | "relaxed")}
                >
                  <option value="default">{copy.eosDefault}</option>
                  <option value="relaxed">{copy.eosRelaxed}</option>
                </select>
              </label>
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.trailingSilence}</span>
                <Input
                  type="number"
                  step="0.05"
                  min="0.1"
                  max="2"
                  value={form.trailing_silence_s}
                  onChange={(e) => set("trailing_silence_s", Number(e.target.value))}
                />
              </label>
            </div>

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
            <span className="mono text-[11px] text-muted-foreground">{logs.length} entries</span>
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

function ModelCard({
  model,
  uploadState,
  de,
  copy,
  onDownload,
  onUpload,
  onRemove,
}: {
  model: VoiceModelStatus;
  uploadState?: UploadState;
  de: boolean;
  copy: VoiceCopy;
  onDownload: () => void;
  onUpload: (file: File | undefined) => void;
  onRemove: () => void;
}) {
  const prog = model.progress;
  const isDownloading = Boolean(prog?.downloading);
  const isUploading = Boolean(uploadState);
  const hasError = Boolean(prog?.error && !isDownloading);
  const stage = prog?.stage || (isDownloading ? "downloading" : "");

  const totalBytes = prog?.bytes_total || Math.round(model.approx_mb * 1_048_576);
  const doneBytes = prog?.bytes_done || 0;
  const dlPct = totalBytes > 0 ? Math.min(100, Math.round((doneBytes / totalBytes) * 100)) : 0;
  const speedText = formatTransferSpeed(prog?.speed_bps);
  const etaText = formatEtaSeconds(Math.max(0, totalBytes - doneBytes), prog?.speed_bps);

  const upPct =
    uploadState && uploadState.total > 0 ? Math.min(100, Math.round((uploadState.loaded / uploadState.total) * 100)) : 0;

  return (
    <div
      className={`flex flex-col justify-between gap-3 rounded-xl border p-3.5 transition ${
        isDownloading || isUploading
          ? "border-primary/55 bg-primary/5"
          : hasError
            ? "border-rose-500/45 bg-rose-500/5"
            : model.present
              ? "border-border/70 bg-muted/15"
              : "border-dashed border-border bg-muted/5"
      }`}
    >
      {/* Header row */}
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-sm font-semibold">{model.title}</span>
            <Badge variant="outline" className={`text-[10px] uppercase ${roleBadgeTone(model.role)}`}>
              {roleLabel(model.role, de)}
            </Badge>
          </div>
          <div className="mono text-[11px] text-muted-foreground mt-0.5 truncate">
            {model.filename} · ~{Number(model.approx_mb.toFixed(1))} MB · {model.license}
          </div>
        </div>

        {isDownloading ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-primary/45 bg-primary/10 text-primary text-[11px]"
          >
            {stage === "queued" ? (
              <ClockIcon className="size-3" />
            ) : stage === "verifying" ? (
              <ShieldCheckIcon className="size-3 animate-pulse" />
            ) : (
              <Loader2Icon className="size-3 animate-spin" />
            )}
            {stageLabel(stage, de)}
          </Badge>
        ) : isUploading ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-primary/45 bg-primary/10 text-primary text-[11px]"
          >
            <Loader2Icon className="size-3 animate-spin" />
            {de ? "Hochladen…" : "Uploading…"}
          </Badge>
        ) : model.present ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[11px]"
          >
            <CheckCircle2Icon className="size-3" />
            {model.verified ? copy.verified : copy.installed}
          </Badge>
        ) : hasError ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-rose-500/45 bg-rose-500/10 text-rose-400 text-[11px]"
          >
            <AlertCircleIcon className="size-3" />
            {de ? "Fehler" : "Failed"}
          </Badge>
        ) : (
          <Badge variant="outline" className="shrink-0 text-[11px] text-muted-foreground">
            {copy.missing}
          </Badge>
        )}
      </div>

      {/* Live Download Progress Panel */}
      {isDownloading ? (
        <div className="flex flex-col gap-1.5 rounded-lg border border-primary/25 bg-background/70 p-2.5">
          <div className="voice-progress-track">
            <div
              className={`voice-progress-fill ${
                stage === "verifying"
                  ? "is-verifying is-indeterminate"
                  : stage === "queued" || stage === "connecting"
                    ? "is-indeterminate"
                    : ""
              }`}
              style={{ width: `${stage === "verifying" ? 100 : Math.max(4, dlPct)}%` }}
            />
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 mono text-[11px] text-muted-foreground">
            <span>
              {stage === "queued"
                ? de
                  ? "Wartet auf freien Slot…"
                  : "Waiting in queue…"
                : stage === "connecting"
                  ? de
                    ? "Verbinde mit Download-Server…"
                    : "Connecting to server…"
                  : stage === "verifying"
                    ? de
                      ? "Prüfe SHA-256-Prüfsumme & lade neu…"
                      : "Verifying SHA-256 & hot-reloading…"
                    : `${formatBytesMb(doneBytes)} / ${formatBytesMb(totalBytes)}`}
            </span>
            <div className="flex items-center gap-2">
              {speedText && stage === "downloading" ? <span className="text-foreground">{speedText}</span> : null}
              {etaText && stage === "downloading" ? <span>{etaText}</span> : null}
              {stage === "downloading" ? <span className="font-semibold text-primary">{dlPct}%</span> : null}
            </div>
          </div>
        </div>
      ) : null}

      {/* Live Upload Progress Panel */}
      {isUploading && uploadState ? (
        <div className="flex flex-col gap-1.5 rounded-lg border border-primary/25 bg-background/70 p-2.5">
          <div className="voice-progress-track">
            <div className="voice-progress-fill" style={{ width: `${Math.max(4, upPct)}%` }} />
          </div>
          <div className="flex items-center justify-between gap-2 mono text-[11px] text-muted-foreground">
            <span>
              {formatBytesMb(uploadState.loaded)} / {formatBytesMb(uploadState.total)}
            </span>
            <span className="font-semibold text-primary">{upPct}%</span>
          </div>
        </div>
      ) : null}

      {/* Inline Download Error Banner with Retry */}
      {hasError && prog?.error ? (
        <div className="flex items-start justify-between gap-2 rounded-lg border border-rose-500/35 bg-rose-500/10 px-2.5 py-2 text-[11px] text-rose-300">
          <span className="break-words">{prog.error}</span>
          {model.downloadable ? (
            <Button type="button" size="sm" variant="outline" className="shrink-0 h-6 px-2 text-[11px]" onClick={onDownload}>
              <RefreshCwIcon className="size-3" />
              {de ? "Nochmal" : "Retry"}
            </Button>
          ) : null}
        </div>
      ) : null}

      {/* Footer metadata & actions */}
      <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
        {model.present ? (
          <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground mono">
            <HardDriveIcon className="size-3" />
            {formatBytesMb(model.size_bytes)}
          </span>
        ) : !model.downloadable ? (
          <span className="text-[11px] text-muted-foreground">
            {de ? "Manueller .onnx-Upload" : "Manual .onnx upload"}
          </span>
        ) : (
          <span />
        )}

        <div className="flex flex-wrap items-center gap-1.5">
          {model.downloadable && !isDownloading ? (
            <Button
              type="button"
              size="sm"
              variant={model.present ? "outline" : "default"}
              onClick={onDownload}
            >
              {model.present ? <RefreshCwIcon className="size-3.5" /> : <DownloadIcon className="size-3.5" />}
              {model.present ? (de ? "Neu laden" : "Re-download") : copy.download}
            </Button>
          ) : null}
          <label
            className={`voice-upload-btn inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-background px-2.5 py-1.5 text-xs font-medium hover:bg-accent ${
              isDownloading || isUploading ? "pointer-events-none opacity-50" : ""
            }`}
          >
            <UploadIcon className="size-3.5" />
            {copy.uploadOnnx}
            <input
              type="file"
              accept=".onnx"
              className="hidden"
              disabled={isDownloading || isUploading}
              onChange={(e) => {
                onUpload(e.target.files?.[0]);
                e.currentTarget.value = "";
              }}
            />
          </label>
          {model.present && !isDownloading ? (
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              title={copy.remove}
              onClick={onRemove}
            >
              <Trash2Icon className="size-3.5 text-muted-foreground" />
            </Button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function stageLabel(stage: string, de: boolean): string {
  if (stage === "queued") return de ? "Warteschlange" : "Queued";
  if (stage === "connecting") return de ? "Verbinde…" : "Connecting…";
  if (stage === "verifying") return de ? "SHA-256…" : "Verifying…";
  return de ? "Lädt…" : "Downloading…";
}

function roleLabel(role: string, de: boolean): string {
  if (role === "vad") return "VAD";
  if (role === "speaker") return de ? "Sprecher" : "Speaker";
  return "VoxLock";
}

function roleBadgeTone(role: string): string {
  if (role === "vad") return "border-sky-500/35 bg-sky-500/10 text-sky-400";
  if (role === "speaker") return "border-emerald-500/35 bg-emerald-500/10 text-emerald-400";
  return "border-primary/40 bg-primary/10 text-primary";
}

function logScopeTone(level: string): string {
  if (level === "error") return "bg-rose-500/15 text-rose-400";
  if (level === "warn") return "bg-amber-500/15 text-amber-300";
  return "bg-muted text-muted-foreground";
}
