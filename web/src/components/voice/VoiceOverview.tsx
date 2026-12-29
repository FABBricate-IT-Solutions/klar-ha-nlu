import {
  ActivityIcon,
  AudioLinesIcon,
  CpuIcon,
  DownloadIcon,
  RadioIcon,
  ShieldCheckIcon,
  SparklesIcon,
  UsersIcon,
} from "lucide-react";
import { toast } from "sonner";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatVoiceTime, voiceApi, type VoiceLiveEnvelope, type VoiceStatus } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoiceOverview({
  status,
  feed,
  copy,
  onOpenView,
  onRefresh,
}: {
  status: VoiceStatus;
  feed: VoiceLiveEnvelope[];
  copy: VoiceCopy;
  onOpenView: (view: "people" | "satellites" | "sessions" | "engine") => void;
  onRefresh: () => void;
}) {
  const { health, settings, models, recent_speaker } = status;
  const downloadableMissing = models.filter((m) => !m.present && m.downloadable);
  const anySpeakerModel = models.some((m) => m.role === "speaker" && m.present);

  const downloadMissing = async () => {
    try {
      await voiceApi.downloadAllModels();
      toast.info(copy.downloading);
      window.setTimeout(onRefresh, 1200);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="flex flex-col gap-5">
      {!health.onnx_compiled ? (
        <Alert>
          <CpuIcon className="size-4" />
          <AlertTitle>Passthrough Mode</AlertTitle>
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
              <Button type="button" size="sm" onClick={() => void downloadMissing()}>
                <DownloadIcon className="size-4" />
                {copy.downloadAvailable} ({downloadableMissing.length})
              </Button>
            ) : null}
            <Button type="button" size="sm" variant="outline" onClick={() => onOpenView("engine")}>
              {copy.openEngine}
            </Button>
          </CardContent>
        </Card>
      ) : null}

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between">
              <span>{copy.wyomingStt}</span>
              <RadioIcon className="size-4 text-muted-foreground" />
            </CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl">
              <span
                className={`size-2.5 rounded-full ${health.wyoming_stt_up ? "bg-emerald-500" : "bg-rose-500"}`}
              />
              {health.wyoming_stt_up ? copy.listening : copy.offline}
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
            <span className="mono">{health.wyoming_stt_addr || "—"}</span>
            <Badge variant={status.ha.connected ? "secondary" : "outline"} className="text-[11px]">
              HA {status.ha.connected ? copy.connected : copy.disconnected}
            </Badge>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between">
              <span>{copy.lastSpeaker}</span>
              <ShieldCheckIcon className="size-4 text-muted-foreground" />
            </CardDescription>
            <CardTitle className="flex items-center gap-2 text-xl">
              {recent_speaker?.speaker?.name ? (
                <>
                  <span
                    className="size-3 rounded-full shrink-0"
                    style={{ background: recent_speaker.speaker.color || "var(--primary)" }}
                  />
                  <span className="truncate">{recent_speaker.speaker.name}</span>
                </>
              ) : (
                <span className="text-muted-foreground font-normal text-base">{copy.noSpeakerYet}</span>
              )}
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
            {recent_speaker ? (
              <>
                <span>{recent_speaker.satellite_name}</span>
                {recent_speaker.speaker.score != null ? (
                  <Badge variant="outline" className="mono text-[11px]">
                    {(recent_speaker.speaker.score * 100).toFixed(0)}%
                  </Badge>
                ) : null}
              </>
            ) : (
              <span>{health.satellites} {copy.tabSatellites}</span>
            )}
          </CardContent>
        </Card>

        <Card className="cursor-pointer transition hover:border-primary/40" onClick={() => onOpenView("people")}>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between">
              <span>{copy.enrolledVoices}</span>
              <UsersIcon className="size-4 text-muted-foreground" />
            </CardDescription>
            <CardTitle className="text-xl mono">
              {health.enrolled_people} / {status.people_count}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {copy.peopleTotal} · {status.sessions_count} {copy.tabSessions}
          </CardContent>
        </Card>

        <Card className="cursor-pointer transition hover:border-primary/40" onClick={() => onOpenView("engine")}>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center justify-between">
              <span>{copy.audioPipeline}</span>
              <AudioLinesIcon className="size-4 text-muted-foreground" />
            </CardDescription>
            <CardTitle className="text-base flex flex-wrap gap-1.5">
              <Badge variant={health.vad_backend === "silero_onnx" ? "default" : "outline"}>{health.vad_backend}</Badge>
              <Badge variant={health.voxlock_loaded ? "default" : "outline"}>
                {health.voxlock_loaded
                  ? `VoxLock${status.voxlock_last_rtf ? ` ${status.voxlock_last_rtf.toFixed(2)}×` : ""}`
                  : "Trim + Denoise"}
              </Badge>
            </CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
            <Badge variant={settings.auto_asr_boost ? "secondary" : "outline"} className="text-[11px]">
              {settings.auto_asr_boost ? copy.asrBoostOn : copy.asrBoostOff}
            </Badge>
            <span className="mono">{settings.stt_upstream_model}</span>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-base">
            <ActivityIcon className="size-4 text-primary" />
            {copy.liveFeed}
          </CardTitle>
        </CardHeader>
        <CardContent>
          {feed.length === 0 ? (
            <p className="text-sm text-muted-foreground">{copy.liveFeedEmpty}</p>
          ) : (
            <div className="flex flex-col divide-y divide-border/60">
              {feed.slice(0, 12).map((ev, idx) => (
                <div key={`${ev.ts ?? ev.ts_ms ?? idx}-${idx}`} className="flex flex-wrap items-center justify-between gap-2 py-2 text-xs">
                  <div className="flex items-center gap-2 min-w-0">
                    <Badge variant="outline" className="mono text-[11px] shrink-0">{ev.event}</Badge>
                    <span className="text-foreground/90 truncate max-w-xl">
                      {formatFeedEvent(ev)}
                    </span>
                  </div>
                  <span className="mono text-muted-foreground shrink-0">
                    {formatVoiceTime(ev.ts, ev.ts_ms)}
                  </span>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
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
    return `"${String(d.transcript || "")}" · ${String(d.stt_ms || 0)} ms`;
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
