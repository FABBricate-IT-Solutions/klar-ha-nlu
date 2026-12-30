import {
  ActivityIcon,
  ArrowRightIcon,
  AudioLinesIcon,
  ChevronRightIcon,
  CpuIcon,
  DownloadIcon,
  RadioIcon,
  ShieldCheckIcon,
  SparklesIcon,
  UsersIcon,
  WavesIcon,
} from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatVoiceTime, voiceApi, type SessionRecord, type VoiceLiveEnvelope, type VoiceStatus } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoiceOverview({
  status,
  sessions,
  feed,
  locale,
  copy,
  onOpenView,
  onOpenSession,
  onRefresh,
}: {
  status: VoiceStatus;
  sessions: SessionRecord[];
  feed: VoiceLiveEnvelope[];
  locale: string;
  copy: VoiceCopy;
  onOpenView: (view: "people" | "satellites" | "sessions" | "engine") => void;
  onOpenSession: (sessionId: string) => void;
  onRefresh: () => void;
}) {
  const [showRawLogs, setShowRawLogs] = useState(false);
  const de = locale.toLowerCase().startsWith("de");
  const { health, settings, models, recent_speaker } = status;
  const downloadableMissing = models.filter((m) => !m.present && m.downloadable);
  const anySpeakerModel = models.some((m) => m.role === "speaker" && m.present);

  const recognizedSessions = sessions.filter((s) => !s.summary.rejected && Boolean(s.summary.speaker?.name));
  const avgSttMs =
    recognizedSessions.length > 0
      ? Math.round(recognizedSessions.reduce((acc, s) => acc + s.stt_ms, 0) / recognizedSessions.length)
      : null;
  const voxlockSessions = sessions.filter((s) => s.summary.isolated_by_voxlock && s.summary.isolation_ms > 0);
  const avgIsoMs =
    voxlockSessions.length > 0
      ? Math.round(voxlockSessions.reduce((acc, s) => acc + s.summary.isolation_ms, 0) / voxlockSessions.length)
      : null;

  const enrolledRatio = status.people_count > 0 ? Math.min(100, Math.round((health.enrolled_people / status.people_count) * 100)) : 0;
  const filteredFeed = showRawLogs ? feed : feed.filter((ev) => ev.event !== "log");

  const activeDownloads = models.filter((m) => m.progress?.downloading);
  const downloadMissing = async () => {
    try {
      await voiceApi.downloadAllModels();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const vadLabel = health.vad_backend === "silero_onnx" ? "Silero VAD v5" : "RMS VAD";
  const speakerModelLabel =
    settings.speaker_model === "light" ? "ReDimNet2 B1" : anySpeakerModel ? "ReDimNet2 B3" : de ? "Kein Modell" : "No model";
  const recentScorePct = recent_speaker?.speaker?.score != null ? Math.round(recent_speaker.speaker.score * 100) : null;

  return (
    <div className="flex flex-col gap-5">
      {!health.onnx_compiled ? (
        <Alert>
          <CpuIcon className="size-4" />
          <AlertTitle>{copy.passthroughTitle}</AlertTitle>
          <AlertDescription>{copy.noOnnxNotice}</AlertDescription>
        </Alert>
      ) : null}

      {health.onnx_compiled && (downloadableMissing.length > 0 || !anySpeakerModel) ? (
        <Card className="border-primary/40 bg-primary/5">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base">
              <SparklesIcon className="size-4 text-primary" />
              {copy.setupBannerTitle}
            </CardTitle>
            <CardDescription>{copy.setupBannerBody}</CardDescription>
          </CardHeader>
          <CardContent className="flex flex-wrap gap-2">
            {downloadableMissing.length > 0 ? (
              <Button
                type="button"
                size="sm"
                disabled={activeDownloads.length > 0}
                onClick={() => void downloadMissing()}
              >
                <DownloadIcon className="size-4" />
                {activeDownloads.length > 0
                  ? copy.downloading
                  : `${copy.downloadAvailable} (${downloadableMissing.length})`}
              </Button>
            ) : null}
            <Button type="button" size="sm" variant="outline" onClick={() => onOpenView("engine")}>
              {copy.openEngine}
            </Button>
          </CardContent>
        </Card>
      ) : null}

      {/* Top 4 KPI Studio Tiles */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Card className="voice-kpi-card">
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between text-xs uppercase tracking-wider">
              <span>{copy.wyomingStt}</span>
              <span className="voice-kpi-icon">
                <RadioIcon className="size-3.5" />
              </span>
            </CardDescription>
            <CardTitle className="flex items-center gap-2.5 text-xl pt-1">
              <span
                className={`size-2.5 rounded-full ${
                  health.wyoming_stt_up ? "bg-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.65)]" : "bg-rose-500"
                }`}
              />
              <span>{health.wyoming_stt_up ? copy.listening : copy.offline}</span>
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
            <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">{health.wyoming_stt_addr || "—"}</span>
            <Badge
              variant="outline"
              className={`text-[11px] ${
                status.ha.connected
                  ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                  : "border-rose-500/35 bg-rose-500/10 text-rose-400"
              }`}
            >
              HA {status.ha.connected ? copy.connected : copy.disconnected}
            </Badge>
          </CardContent>
        </Card>

        <Card className="voice-kpi-card">
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between text-xs uppercase tracking-wider">
              <span>{copy.lastSpeaker}</span>
              <span className="voice-kpi-icon">
                <ShieldCheckIcon className="size-3.5" />
              </span>
            </CardDescription>
            <CardTitle className="flex items-center gap-2.5 text-xl pt-1">
              {recent_speaker?.speaker?.name ? (
                <>
                  <span
                    className="voice-avatar-sm"
                    style={{ background: recent_speaker.speaker.color || "var(--primary)" }}
                  >
                    {recent_speaker.speaker.name.slice(0, 1).toUpperCase()}
                  </span>
                  <span className="truncate">{recent_speaker.speaker.name}</span>
                </>
              ) : (
                <span className="text-muted-foreground font-normal text-base">{copy.noSpeakerYet}</span>
              )}
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-1.5 text-xs text-muted-foreground">
            {recent_speaker ? (
              <>
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate">{recent_speaker.satellite_name}</span>
                  {recentScorePct != null ? (
                    <span className="mono font-medium text-foreground">{recentScorePct}%</span>
                  ) : null}
                </div>
                {recentScorePct != null ? (
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
                    <div
                      className="h-full rounded-full transition-all"
                      style={{
                        width: `${Math.min(100, recentScorePct)}%`,
                        background: recent_speaker.speaker.color || "var(--primary)",
                      }}
                    />
                  </div>
                ) : null}
              </>
            ) : (
              <span>
                {health.satellites} {copy.tabSatellites}
              </span>
            )}
          </CardContent>
        </Card>

        <Card className="voice-kpi-card cursor-pointer" onClick={() => onOpenView("people")}>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between text-xs uppercase tracking-wider">
              <span>{copy.enrolledVoices}</span>
              <span className="voice-kpi-icon">
                <UsersIcon className="size-3.5" />
              </span>
            </CardDescription>
            <CardTitle className="flex items-baseline gap-1.5 text-xl pt-1 mono">
              <span>{health.enrolled_people}</span>
              <span className="text-sm font-normal text-muted-foreground">/ {status.people_count}</span>
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-1.5 text-xs text-muted-foreground">
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
              <div className="h-full rounded-full bg-primary transition-all" style={{ width: `${enrolledRatio}%` }} />
            </div>
            <div className="flex items-center justify-between">
              <span>{copy.peopleTotal}</span>
              <span className="mono">{status.sessions_count} {copy.tabSessions}</span>
            </div>
          </CardContent>
        </Card>

        <Card className="voice-kpi-card cursor-pointer" onClick={() => onOpenView("engine")}>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between text-xs uppercase tracking-wider">
              <span>{copy.audioPipeline}</span>
              <span className="voice-kpi-icon">
                <AudioLinesIcon className="size-3.5" />
              </span>
            </CardDescription>
            <CardTitle className="text-sm flex flex-wrap gap-1.5 pt-1">
              <Badge variant={health.vad_backend === "silero_onnx" ? "secondary" : "outline"} className="text-[11px]">
                {vadLabel}
              </Badge>
              <Badge variant={health.voxlock_loaded ? "default" : "outline"} className="text-[11px]">
                {health.voxlock_loaded
                  ? `VoxLock${status.voxlock_last_rtf ? ` ${status.voxlock_last_rtf.toFixed(2)}×` : ""}`
                  : "Trim + Denoise"}
              </Badge>
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
            <Badge
              variant="outline"
              className={`text-[11px] ${
                settings.auto_asr_boost ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400" : ""
              }`}
            >
              {settings.auto_asr_boost ? copy.asrBoostOn : copy.asrBoostOff}
            </Badge>
            <span className="mono truncate">{settings.stt_upstream_model}</span>
          </CardContent>
        </Card>
      </div>

      {/* Live Signal Pipeline Strip */}
      <Card>
        <CardContent className="py-3.5">
          <div className="voice-pipeline-strip">
            <PipelineStage
              label={de ? "Eingang" : "Input"}
              value={`${health.satellites} ${copy.tabSatellites}`}
              active={health.wyoming_stt_up}
            />
            <ArrowRightIcon className="size-3.5 text-muted-foreground/60 shrink-0 hidden sm:block" />
            <PipelineStage
              label="VAD"
              value={vadLabel}
              active={health.vad_backend === "silero_onnx"}
            />
            <ArrowRightIcon className="size-3.5 text-muted-foreground/60 shrink-0 hidden sm:block" />
            <PipelineStage
              label={de ? "Sprecher" : "Speaker"}
              value={speakerModelLabel}
              active={anySpeakerModel}
            />
            <ArrowRightIcon className="size-3.5 text-muted-foreground/60 shrink-0 hidden sm:block" />
            <PipelineStage
              label={de ? "Isolation" : "Isolation"}
              value={health.voxlock_loaded ? (avgIsoMs ? `VoxLock · Ø ${avgIsoMs} ms` : "VoxLock v2") : "Wiener Trim"}
              active={health.voxlock_loaded && settings.voice_isolation}
            />
            <ArrowRightIcon className="size-3.5 text-muted-foreground/60 shrink-0 hidden sm:block" />
            <PipelineStage
              label="Upstream STT"
              value={avgSttMs ? `${settings.stt_upstream_model} · Ø ${avgSttMs} ms` : settings.stt_upstream_model}
              active={Boolean(settings.stt_upstream_model)}
            />
          </div>
        </CardContent>
      </Card>

      {/* Bottom 2-Column Workspace: Live Signal Feed + Recent Sessions Quick Peek */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        <Card className="lg:col-span-7">
          <CardHeader className="pb-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-2 text-base">
                <ActivityIcon className="size-4 text-primary" />
                {copy.liveFeed}
              </CardTitle>
              <button
                type="button"
                onClick={() => setShowRawLogs((v) => !v)}
                className="text-xs text-muted-foreground hover:text-foreground transition underline-offset-2 hover:underline"
              >
                {showRawLogs
                  ? de ? "Logs ausblenden" : "Hide raw logs"
                  : de ? "Logs einblenden" : "Show raw logs"}
              </button>
            </div>
          </CardHeader>
          <CardContent>
            {filteredFeed.length === 0 ? (
              <div className="rounded-lg border border-dashed border-border/70 bg-muted/15 px-4 py-6 text-center text-sm text-muted-foreground">
                {copy.liveFeedEmpty}
              </div>
            ) : (
              <div className="flex flex-col divide-y divide-border/50 max-h-80 overflow-y-auto pr-1">
                {filteredFeed.slice(0, 18).map((ev, idx) => (
                  <div
                    key={`${ev.ts ?? ev.ts_ms ?? idx}-${idx}`}
                    className="flex items-center justify-between gap-3 py-2 text-xs"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <Badge variant="outline" className={`mono text-[10px] shrink-0 ${eventToneClass(ev.event)}`}>
                        {eventLabel(ev.event, de)}
                      </Badge>
                      <span className="text-foreground/90 truncate">{formatFeedEvent(ev)}</span>
                    </div>
                    <span className="mono text-[11px] text-muted-foreground shrink-0">
                      {formatVoiceTime(ev.ts, ev.ts_ms)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>

        <Card className="lg:col-span-5">
          <CardHeader className="pb-3">
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-2 text-base">
                <WavesIcon className="size-4 text-primary" />
                {de ? "Letzte Aufnahmen" : "Recent Turns"}
              </CardTitle>
              <Button type="button" size="sm" variant="ghost" onClick={() => onOpenView("sessions")}>
                {de ? "Alle" : "All"}
                <ChevronRightIcon className="size-3.5" />
              </Button>
            </div>
          </CardHeader>
          <CardContent>
            {sessions.length === 0 ? (
              <div className="rounded-lg border border-dashed border-border/70 bg-muted/15 px-4 py-6 text-center text-sm text-muted-foreground">
                {copy.sessionsEmpty}
              </div>
            ) : (
              <div className="flex flex-col gap-2">
                {sessions.slice(0, 5).map((s) => (
                  <button
                    key={s.id}
                    type="button"
                    onClick={() => onOpenSession(s.id)}
                    className="flex flex-col gap-1 rounded-lg border border-border/60 bg-muted/15 px-3 py-2 text-left transition hover:border-primary/45 hover:bg-muted/30"
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <div className="flex items-center gap-1.5 min-w-0">
                        {s.summary.speaker?.name ? (
                          <span className="inline-flex items-center gap-1.5 font-medium text-foreground">
                            <span
                              className="size-2 rounded-full shrink-0"
                              style={{ background: s.summary.speaker.color || "var(--primary)" }}
                            />
                            <span className="truncate">{s.summary.speaker.name}</span>
                          </span>
                        ) : (
                          <span className="text-muted-foreground">{copy.unknownSpeaker}</span>
                        )}
                        {s.summary.isolated_by_voxlock ? (
                          <Badge variant="secondary" className="text-[10px] px-1.5 py-0">
                            VoxLock
                          </Badge>
                        ) : null}
                        {s.summary.rejected ? (
                          <Badge variant="destructive" className="text-[10px] px-1.5 py-0">
                            {copy.rejectedBadge}
                          </Badge>
                        ) : null}
                      </div>
                      <span className="mono text-[11px] text-muted-foreground shrink-0">
                        {formatVoiceTime(s.created_at)}
                      </span>
                    </div>
                    <p className="text-sm text-foreground/95 truncate">{s.transcript || "—"}</p>
                    <div className="flex items-center gap-2 mono text-[11px] text-muted-foreground">
                      <span className="truncate">{s.satellite_name}</span>
                      <span>· {s.stt_ms} ms</span>
                      {s.summary.isolation_ms > 0 ? <span>· Iso {s.summary.isolation_ms} ms</span> : null}
                    </div>
                  </button>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}

function PipelineStage({ label, value, active }: { label: string; value: string; active: boolean }) {
  return (
    <div className="voice-pipeline-stage">
      <div className="flex items-center gap-1.5 text-[10px] uppercase tracking-wider text-muted-foreground">
        <span className={`size-1.5 rounded-full ${active ? "bg-emerald-500" : "bg-muted-foreground/50"}`} />
        <span>{label}</span>
      </div>
      <span className="mono text-xs font-medium text-foreground truncate">{value}</span>
    </div>
  );
}

function eventLabel(ev: string, de: boolean): string {
  if (ev === "turn_started") return de ? "Turn" : "Turn";
  if (ev === "speaker") return de ? "Sprecher" : "Speaker";
  if (ev === "session_created") return "Session";
  if (ev === "satellite_state") return de ? "Satellit" : "Satellite";
  if (ev === "model_ready") return de ? "Modell" : "Model";
  if (ev === "log") return "Log";
  return ev;
}

function eventToneClass(ev: string): string {
  if (ev === "speaker") return "border-emerald-500/35 bg-emerald-500/10 text-emerald-400";
  if (ev === "session_created") return "border-primary/40 bg-primary/10 text-primary";
  if (ev === "turn_started") return "border-sky-500/35 bg-sky-500/10 text-sky-400";
  if (ev === "satellite_state") return "border-amber-500/35 bg-amber-500/10 text-amber-400";
  return "text-muted-foreground";
}

function formatFeedEvent(ev: VoiceLiveEnvelope): string {
  const d = ev.data || {};
  if (ev.event === "speaker") {
    return `${String(d.satellite_name || d.satellite_id || "")}: ${String(d.state || "unknown")}`;
  }
  if (ev.event === "satellite_state") {
    return `${String(d.entity_id || "")} → ${String(d.state || "")}`;
  }
  if (ev.event === "turn_started") {
    return `${String(d.satellite_name || "")} (${String(d.language || "")})`;
  }
  if (ev.event === "session_created") {
    return `„${String(d.transcript || "")}“ · ${String(d.stt_ms || 0)} ms`;
  }
  if (ev.event === "model_ready") {
    return `${String(d.filename || "")} ready`;
  }
  if (ev.event === "log") {
    const scope = String(d.target || d.source || d.level || "voice");
    return `[${scope}] ${String(d.message || "")}`;
  }
  return JSON.stringify(d).slice(0, 120);
}
