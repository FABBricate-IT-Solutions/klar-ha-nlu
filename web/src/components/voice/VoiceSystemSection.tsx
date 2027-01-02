import { GaugeIcon, ServerIcon, TerminalIcon, Volume2Icon } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import type { Messages } from "../../i18n";
import { VoiceThresholdSlider } from "./VoiceThresholdSlider";
import {
  formatVoiceTime,
  voiceApi,
  type RejectFeedbackMode,
  type VoiceLogEntry,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoiceSystemSection({
  status,
  logs,
  form,
  set,
  msg,
  de,
  copy,
}: {
  status: VoiceStatus;
  logs: VoiceLogEntry[];
  form: VoiceSettings;
  set: <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => void;
  msg: Messages;
  de: boolean;
  copy: VoiceCopy;
}) {
  const isLightModel = form.speaker_model === "light";
  const recKey: "recognition_threshold_light" | "recognition_threshold_accurate" = isLightModel
    ? "recognition_threshold_light"
    : "recognition_threshold_accurate";
  const otherKey: "other_voice_threshold_light" | "other_voice_threshold_accurate" = isLightModel
    ? "other_voice_threshold_light"
    : "other_voice_threshold_accurate";

  const [subTab, setSubTab] = useState<"bridge" | "thresholds" | "logs">("bridge");

  return (
    <div className="flex flex-col gap-4">
      <div className="klar-segmented" role="tablist" aria-label={de ? "System-Unterseiten" : "System subsections"}>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === "bridge"}
          className={subTab === "bridge" ? "is-active" : ""}
          onClick={() => setSubTab("bridge")}
        >
          <ServerIcon className="size-3.5" />
          {de ? "HA-Bridge & Aufbewahrung" : "HA Bridge & Retention"}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === "thresholds"}
          className={subTab === "thresholds" ? "is-active" : ""}
          onClick={() => setSubTab("thresholds")}
        >
          <GaugeIcon className="size-3.5" />
          {de ? "Sprechererkennung & Feedback" : "Recognition & Feedback"}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={subTab === "logs"}
          className={subTab === "logs" ? "is-active" : ""}
          onClick={() => setSubTab("logs")}
        >
          <TerminalIcon className="size-3.5" />
          {de ? "Live-Logs" : "Live Logs"}
          <span className="voice-tab-count">{logs.length}</span>
        </button>
      </div>

      {subTab === "bridge" ? (
        <Card>
          <CardHeader className="pb-3">
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-2 text-base">
                <ServerIcon className="size-4 text-primary" />
                {copy.haBridgeTitle}
              </CardTitle>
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
          </CardHeader>
          <CardContent className="flex flex-col gap-3 text-xs">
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
            <label
              data-checked={form.publish_ha_sensors ? "true" : "false"}
              className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer"
            >
              <span>{copy.publishHaSensors}</span>
              <Switch checked={form.publish_ha_sensors} onCheckedChange={(v) => set("publish_ha_sensors", v)} />
            </label>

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
          </CardContent>
        </Card>
      ) : null}

      {subTab === "thresholds" ? (
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base">
              <GaugeIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
              {de ? "Sprechererkennung & Ablehnungs-Feedback" : "Speaker Recognition & Reject Feedback"}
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

            <VoiceThresholdSlider
              recValue={form[recKey]}
              otherValue={form[otherKey]}
              recLabel={copy.recThresholdLabel}
              otherLabel={copy.otherThresholdLabel}
              msg={msg}
              de={de}
              onRecChange={(v) => set(recKey, v)}
              onOtherChange={(v) => set(otherKey, v)}
            />

            <div className="border-t border-border/60 pt-3 flex flex-col gap-3">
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
          </CardContent>
        </Card>
      ) : null}

      {subTab === "logs" ? (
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
      ) : null}
    </div>
  );
}

function logScopeTone(level: string): string {
  if (level === "error") return "bg-rose-500/15 text-rose-400";
  if (level === "warn") return "bg-amber-500/15 text-amber-300";
  return "bg-muted text-muted-foreground";
}
