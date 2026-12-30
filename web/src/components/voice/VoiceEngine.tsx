import { SaveIcon, ServerIcon, TerminalIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { VoiceModelsCard } from "./VoiceModelsCard";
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

  const isLightModel = form.speaker_model === "light";
  const recKey: "recognition_threshold_light" | "recognition_threshold_accurate" = isLightModel
    ? "recognition_threshold_light"
    : "recognition_threshold_accurate";
  const otherKey: "other_voice_threshold_light" | "other_voice_threshold_accurate" = isLightModel
    ? "other_voice_threshold_light"
    : "other_voice_threshold_accurate";

  const save = async () => {
    setSaving(true);
    try {
      const payload: Partial<VoiceSettings> = { ...form };
      delete payload.ha_token_set;
      delete payload.stt_upstream_api_key_set;
      if (!payload.ha_token?.trim()) delete payload.ha_token;
      if (!payload.stt_upstream_api_key?.trim()) delete payload.stt_upstream_api_key;
      const saved = await voiceApi.patchSettings(payload);
      setForm(saved);
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex flex-col gap-5">
      <VoiceModelsCard models={status.models} de={de} copy={copy} onRefresh={onRefresh} />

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
                <option value="audiocpp_live">audio.cpp Live HTTP Stream (Voxtral Realtime)</option>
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
              <div className="grid gap-3 sm:grid-cols-2">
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
                  onChange={(e) => set("finished_speaking", e.target.value as "fast" | "default" | "relaxed")}
                >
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

            <div className="grid gap-3 sm:grid-cols-3">
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.recThresholdLabel}</span>
                <Input
                  type="number"
                  step="0.01"
                  min="0.1"
                  max="0.95"
                  value={form[recKey]}
                  onChange={(e) => set(recKey, Math.max(0.1, Math.min(0.95, Number(e.target.value) || 0.5)))}
                />
              </label>
              <label className="voice-field flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{copy.otherThresholdLabel}</span>
                <Input
                  type="number"
                  step="0.01"
                  min="0.05"
                  max="0.85"
                  value={form[otherKey]}
                  onChange={(e) => set(otherKey, Math.max(0.05, Math.min(0.85, Number(e.target.value) || 0.29)))}
                />
              </label>
              <label className="voice-field flex flex-col gap-1">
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

            <div className="mt-1 border-t border-border/60 pt-3 flex flex-col gap-3">
              <span className="text-sm font-medium">
                {de ? "Aufbewahrung & automatische Bereinigung" : "Retention & automatic cleanup"}
              </span>
              <div className="grid gap-3 sm:grid-cols-2">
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
