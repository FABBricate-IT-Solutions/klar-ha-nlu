import { CheckCircle2Icon, DownloadIcon, RefreshCwIcon, SaveIcon, Trash2Icon, UploadIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  formatVoiceTime,
  voiceApi,
  type VoiceLogEntry,
  type VoiceModelStatus,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoiceEngine({
  status,
  logs,
  copy,
  onRefresh,
}: {
  status: VoiceStatus;
  logs: VoiceLogEntry[];
  copy: VoiceCopy;
  onRefresh: () => void;
}) {
  const [draftOverride, setDraftOverride] = useState<VoiceSettings | null>(null);
  const [saving, setSaving] = useState(false);
  const draft = draftOverride ?? status.settings;
  const setDraft = (next: VoiceSettings) => setDraftOverride(next);

  const save = async () => {
    setSaving(true);
    try {
      await voiceApi.patchSettings(draft);
      setDraftOverride(null);
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const downloadOne = async (key: string) => {
    try {
      await voiceApi.downloadModel(key);
      toast.info(copy.downloading);
      window.setTimeout(onRefresh, 1000);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const uploadOne = async (key: string, file: File | null) => {
    if (!file) return;
    try {
      await voiceApi.uploadModel(key, file);
      toast.success(`${file.name} uploaded`);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const deleteOne = async (key: string) => {
    try {
      await voiceApi.deleteModel(key);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="flex flex-col gap-5">
      {/* ONNX Models */}
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">{copy.modelsTitle}</CardTitle>
              <CardDescription>{copy.modelsSubtitle}</CardDescription>
            </div>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void voiceApi.downloadAllModels().then(() => { toast.info(copy.downloading); onRefresh(); })}
            >
              <DownloadIcon className="size-4" />
              {copy.downloadAvailable}
            </Button>
          </div>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-2">
          {status.models.map((m) => (
            <ModelCard
              key={m.key}
              model={m}
              copy={copy}
              onDownload={() => void downloadOne(m.key)}
              onUpload={(f) => void uploadOne(m.key, f)}
              onDelete={() => void deleteOne(m.key)}
            />
          ))}
        </CardContent>
      </Card>

      <div className="grid gap-4 lg:grid-cols-2">
        {/* Upstream STT */}
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="text-base">{copy.upstreamTitle}</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-3 text-xs">
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground">{copy.upstreamMode}</span>
              <select
                className="h-9 rounded-md border border-input bg-background px-2.5 text-sm"
                value={draft.stt_upstream_mode}
                onChange={(e) =>
                  setDraft({ ...draft, stt_upstream_mode: e.target.value as VoiceSettings["stt_upstream_mode"] })
                }
              >
                <option value="openai_http">OpenAI HTTP (/v1/audio/transcriptions)</option>
                <option value="audiocpp_live">audio.cpp Live PCM (/v1/audio/transcriptions/live)</option>
                <option value="wyoming">Wyoming TCP (wyoming-whisper / faster-whisper)</option>
              </select>
            </label>

            {draft.stt_upstream_mode === "wyoming" ? (
              <div className="grid gap-2 sm:grid-cols-3">
                <label className="voice-field flex flex-col gap-1 sm:col-span-2">
                  <span className="text-muted-foreground">{copy.wyomingHost}</span>
                  <Input
                    value={draft.stt_upstream_wyoming_host}
                    onChange={(e) => setDraft({ ...draft, stt_upstream_wyoming_host: e.target.value })}
                  />
                </label>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground">{copy.wyomingPort}</span>
                  <Input
                    type="number"
                    value={draft.stt_upstream_wyoming_port}
                    onChange={(e) => setDraft({ ...draft, stt_upstream_wyoming_port: Number(e.target.value) || 10300 })}
                  />
                </label>
              </div>
            ) : (
              <>
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground">{copy.upstreamUrl}</span>
                  <Input
                    value={draft.stt_upstream_url}
                    onChange={(e) => setDraft({ ...draft, stt_upstream_url: e.target.value })}
                  />
                </label>
                <div className="grid gap-2 sm:grid-cols-2">
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground">{copy.upstreamModel}</span>
                    <Input
                      value={draft.stt_upstream_model}
                      onChange={(e) => setDraft({ ...draft, stt_upstream_model: e.target.value })}
                    />
                  </label>
                  <label className="voice-field flex flex-col gap-1">
                    <span className="text-muted-foreground">{copy.upstreamApiKey}</span>
                    <Input
                      type="password"
                      value={draft.stt_upstream_api_key}
                      onChange={(e) => setDraft({ ...draft, stt_upstream_api_key: e.target.value })}
                    />
                  </label>
                </div>
              </>
            )}

            <label className="voice-toggle flex items-center justify-between gap-2 rounded-lg border border-border/60 px-3 py-2 cursor-pointer">
              <span>{copy.autoAsrBoost}</span>
              <Switch
                checked={draft.auto_asr_boost}
                onCheckedChange={(v) => setDraft({ ...draft, auto_asr_boost: v })}
              />
            </label>

            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground">{copy.customPrompt}</span>
              <Input
                value={draft.stt_prompt}
                onChange={(e) => setDraft({ ...draft, stt_prompt: e.target.value })}
              />
            </label>
          </CardContent>
        </Card>

        {/* HA Bridge & DSP Tuning */}
        <Card>
          <CardHeader className="pb-3">
            <div className="flex items-center justify-between">
              <CardTitle className="text-base">{copy.haBridgeTitle}</CardTitle>
              <div className="flex items-center gap-2">
                <Badge variant={status.ha.connected ? "default" : "outline"}>
                  {status.ha.connected ? copy.connected : copy.disconnected}
                </Badge>
                <Button
                  type="button"
                  size="icon-sm"
                  variant="ghost"
                  onClick={() => void voiceApi.refreshHa().then(onRefresh).catch((e: unknown) => toast.error(String(e)))}
                >
                  <RefreshCwIcon className="size-3.5" />
                </Button>
              </div>
            </div>
          </CardHeader>
          <CardContent className="flex flex-col gap-3 text-xs">
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground">{copy.haUrl}</span>
              <Input
                placeholder="http://homeassistant.local:8123"
                value={draft.ha_url}
                onChange={(e) => setDraft({ ...draft, ha_url: e.target.value })}
              />
            </label>
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground">{copy.haToken}</span>
              <Input
                type="password"
                value={draft.ha_token}
                onChange={(e) => setDraft({ ...draft, ha_token: e.target.value })}
              />
            </label>
            <label className="voice-toggle flex items-center justify-between gap-2 rounded-lg border border-border/60 px-3 py-2 cursor-pointer">
              <span>{copy.publishHaSensors}</span>
              <Switch
                checked={draft.publish_ha_sensors}
                onCheckedChange={(v) => setDraft({ ...draft, publish_ha_sensors: v })}
              />
            </label>

            <div className="grid gap-2 sm:grid-cols-2 pt-2 border-t border-border/60">
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground">{copy.speakerModel}</span>
                <select
                  className="h-9 rounded-md border border-input bg-background px-2 text-sm"
                  value={draft.speaker_model}
                  onChange={(e) => setDraft({ ...draft, speaker_model: e.target.value })}
                >
                  <option value="auto">Auto</option>
                  <option value="accurate">Accurate (ReDimNet2 B3)</option>
                  <option value="light">Light (ReDimNet2 B1)</option>
                </select>
              </label>
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground">{copy.finishedSpeaking}</span>
                <select
                  className="h-9 rounded-md border border-input bg-background px-2 text-sm"
                  value={draft.finished_speaking}
                  onChange={(e) => setDraft({ ...draft, finished_speaking: e.target.value as "default" | "relaxed" })}
                >
                  <option value="default">{copy.eosDefault}</option>
                  <option value="relaxed">{copy.eosRelaxed}</option>
                </select>
              </label>
            </div>

            <div className="grid gap-2 sm:grid-cols-2">
              <label className="voice-toggle flex items-center justify-between gap-2 rounded-lg border border-border/60 px-3 py-2 cursor-pointer">
                <span>{copy.voxlockIsolation}</span>
                <Switch checked={draft.voice_isolation} onCheckedChange={(v) => setDraft({ ...draft, voice_isolation: v })} />
              </label>
              <label className="voice-toggle flex items-center justify-between gap-2 rounded-lg border border-border/60 px-3 py-2 cursor-pointer">
                <span>{copy.denoise}</span>
                <Switch checked={draft.spectral_denoise} onCheckedChange={(v) => setDraft({ ...draft, spectral_denoise: v })} />
              </label>
            </div>

            <div className="flex justify-end pt-1">
              <Button type="button" onClick={() => void save()} disabled={saving}>
                <SaveIcon className="size-4" />
                {copy.saveChanges}
              </Button>
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Diagnostic Logs */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">{copy.logsTitle}</CardTitle>
        </CardHeader>
        <CardContent>
          <div className="max-h-56 overflow-y-auto rounded-lg bg-muted/30 p-3 font-mono text-xs flex flex-col gap-1">
            {logs.length === 0 ? (
              <span className="text-muted-foreground">—</span>
            ) : (
              logs.slice(-40).reverse().map((l, idx) => (
                <div key={`${l.ts ?? l.ts_ms ?? idx}-${idx}`} className="flex gap-2">
                  <span className="text-muted-foreground shrink-0">{formatVoiceTime(l.ts, l.ts_ms)}</span>
                  <span className="text-primary shrink-0">[{l.target || l.source || l.level || "voice"}]</span>
                  <span className="break-all">{l.message}</span>
                </div>
              ))
            )}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

function ModelCard({
  model,
  copy,
  onDownload,
  onUpload,
  onDelete,
}: {
  model: VoiceModelStatus;
  copy: VoiceCopy;
  onDownload: () => void;
  onUpload: (f: File | null) => void;
  onDelete: () => void;
}) {
  const prog = model.progress;
  const pct =
    prog && prog.downloading && prog.bytes_total
      ? Math.min(100, Math.round((prog.bytes_done / prog.bytes_total) * 100))
      : null;

  return (
    <div className="flex flex-col justify-between gap-2.5 rounded-xl border border-border/70 bg-muted/15 p-3">
      <div className="flex items-start justify-between gap-2">
        <div>
          <p className="text-sm font-medium">{model.title}</p>
          <p className="mono text-[11px] text-muted-foreground">
            {model.filename} · ~{Number(model.approx_mb.toFixed(1))} MB · {model.license}
          </p>
        </div>
        {model.present ? (
          <Badge variant="default" className="gap-1 text-[11px]">
            <CheckCircle2Icon className="size-3" />
            {model.verified ? copy.verified : copy.installed}
          </Badge>
        ) : (
          <Badge variant="outline" className="text-[11px]">{copy.missing}</Badge>
        )}
      </div>

      {prog?.downloading ? (
        <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
          <div className="h-full bg-primary transition-all" style={{ width: `${pct ?? 40}%` }} />
        </div>
      ) : null}
      {prog?.error ? <p className="text-xs text-rose-400">{prog.error}</p> : null}

      <div className="flex flex-wrap items-center gap-2">
        {model.downloadable && !model.present ? (
          <Button type="button" size="sm" onClick={onDownload} disabled={Boolean(prog?.downloading)}>
            <DownloadIcon className="size-3.5" />
            {prog?.downloading ? copy.downloading : copy.download}
          </Button>
        ) : null}
        <label className="voice-upload-btn inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-background px-2.5 py-1.5 text-xs font-medium hover:bg-accent transition">
          <UploadIcon className="size-3.5" />
          <span>{copy.uploadOnnx}</span>
          <input
            type="file"
            accept=".onnx"
            className="hidden"
            onChange={(e) => onUpload(e.target.files?.[0] || null)}
          />
        </label>
        {model.present ? (
          <Button type="button" size="sm" variant="ghost" onClick={onDelete}>
            <Trash2Icon className="size-3.5" />
            {copy.remove}
          </Button>
        ) : null}
      </div>
    </div>
  );
}
