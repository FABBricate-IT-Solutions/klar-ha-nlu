import {
  CheckCircle2Icon,
  CpuIcon,
  DownloadIcon,
  HardDriveIcon,
  SaveIcon,
  ServerIcon,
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
import { formatVoiceTime, voiceApi, type VoiceLogEntry, type VoiceSettings, type VoiceStatus } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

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
      toast.info(copy.downloading);
      window.setTimeout(onRefresh, 1200);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const upload = async (key: string, file: File | undefined) => {
    if (!file) return;
    try {
      await voiceApi.uploadModel(key, file);
      toast.success(copy.installed);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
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
              </CardTitle>
              <CardDescription>{copy.modelsSubtitle}</CardDescription>
            </div>
            {status.models.some((m) => !m.present && m.downloadable) ? (
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => void voiceApi.downloadAllModels().then(() => toast.info(copy.downloading))}
              >
                <DownloadIcon className="size-4" />
                {copy.downloadAvailable}
              </Button>
            ) : null}
          </div>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-2">
          {status.models.map((m) => (
            <div
              key={m.key}
              className={`flex flex-col justify-between gap-3 rounded-xl border p-3.5 transition ${
                m.present ? "border-border/70 bg-muted/15" : "border-dashed border-border bg-muted/5"
              }`}
            >
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="text-sm font-semibold">{m.title}</span>
                    <Badge variant="outline" className={`text-[10px] uppercase ${roleBadgeTone(m.role)}`}>
                      {roleLabel(m.role, de)}
                    </Badge>
                  </div>
                  <div className="mono text-[11px] text-muted-foreground mt-0.5 truncate">
                    {m.filename} · ~{Number(m.approx_mb.toFixed(1))} MB · {m.license}
                  </div>
                </div>
                {m.present ? (
                  <Badge
                    variant="outline"
                    className="shrink-0 gap-1 border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[11px]"
                  >
                    <CheckCircle2Icon className="size-3" />
                    {m.verified ? copy.verified : copy.installed}
                  </Badge>
                ) : (
                  <Badge variant="outline" className="shrink-0 text-[11px] text-muted-foreground">
                    {copy.missing}
                  </Badge>
                )}
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                {m.present ? (
                  <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground mono">
                    <HardDriveIcon className="size-3" />
                    {(m.size_bytes / (1024 * 1024)).toFixed(1)} MB
                  </span>
                ) : (
                  <span />
                )}

                <div className="flex flex-wrap items-center gap-1.5">
                  {m.downloadable && !m.present ? (
                    <Button type="button" size="sm" variant="secondary" onClick={() => void download(m.key)}>
                      <DownloadIcon className="size-3.5" />
                      {m.progress?.downloading ? copy.downloading : copy.download}
                    </Button>
                  ) : null}
                  <label className="voice-upload-btn inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-background px-2.5 py-1.5 text-xs font-medium hover:bg-accent">
                    <UploadIcon className="size-3.5" />
                    {copy.uploadOnnx}
                    <input
                      type="file"
                      accept=".onnx"
                      className="hidden"
                      onChange={(e) => void upload(m.key, e.target.files?.[0])}
                    />
                  </label>
                  {m.present ? (
                    <Button
                      type="button"
                      size="icon-sm"
                      variant="ghost"
                      title={copy.remove}
                      onClick={() => void remove(m.key)}
                    >
                      <Trash2Icon className="size-3.5 text-muted-foreground" />
                    </Button>
                  ) : null}
                </div>
              </div>
            </div>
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
