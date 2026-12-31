import {
  ArrowRightIcon,
  AudioLinesIcon,
  DownloadIcon,
  MicIcon,
  RadioIcon,
  SettingsIcon,
  ShieldCheckIcon,
  SparklesIcon,
  UsersIcon,
} from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { VoiceHealthSummary } from "../../api";
import { voiceApi, type VoiceStatus } from "../voice/voiceApi";
import { voiceCopy } from "../voice/voiceCopy";

export function DashboardVoiceCard({
  voiceHealth,
  locale,
  onOpenVoicePeople,
  onOpenVoiceSatellites,
  onOpenVoiceSettings,
  onOpenConversations,
}: {
  voiceHealth: VoiceHealthSummary;
  locale: string;
  onOpenVoicePeople?: () => void;
  onOpenVoiceSatellites?: () => void;
  onOpenVoiceSettings?: () => void;
  onOpenConversations?: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const copy = voiceCopy(locale);
  const [status, setStatus] = useState<VoiceStatus | null>(null);

  useEffect(() => {
    let alive = true;
    voiceApi
      .status()
      .then((next) => {
        if (alive) setStatus(next);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [voiceHealth]);

  const health = status?.health ?? voiceHealth;
  const settings = status?.settings;
  const models = status?.models ?? [];
  const recent = status?.recent_speaker;
  const recentScorePct = recent?.speaker?.score != null ? Math.round(recent.speaker.score * 100) : null;
  const vadLabel = health.vad_backend === "silero_onnx" ? "Silero VAD v5" : "RMS VAD";
  const anySpeakerModel = models.some((m) => m.role === "speaker" && m.present) || health.available_models.length > 0;
  const speakerModelLabel =
    settings?.speaker_model === "light" ? "ReDimNet2 B1" : anySpeakerModel ? "ReDimNet2 B3" : de ? "Kein Modell" : "No model";
  const downloadableMissing = models.filter((m) => !m.present && m.downloadable);
  const peopleTotal = status?.people_count ?? health.enrolled_people;
  const enrolledPct = peopleTotal > 0 ? Math.min(100, Math.round((health.enrolled_people / peopleTotal) * 100)) : 0;
  const sttDisplayName =
    settings?.stt_upstream_mode === "ha_stt"
      ? status?.ha?.stt_entities?.find((e) => e.entity_id === settings.stt_upstream_ha_entity)?.name
        || settings.stt_upstream_ha_entity
        || "HA STT"
      : settings?.stt_upstream_mode === "local_onnx"
        ? settings.local_stt_model || "local_onnx"
        : settings?.stt_upstream_model || "";

  const downloadMissing = async () => {
    try {
      await voiceApi.downloadAllModels();
      toast.success(copy.downloading);
      const next = await voiceApi.status();
      setStatus(next);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Card className="mb-5 klar-surface-card klar-voice-home-card">
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2.5 min-w-0">
            <CardTitle className="flex items-center gap-2 text-base">
              <span className="klar-voice-badge-icon" aria-hidden="true">
                <AudioLinesIcon className="size-4" />
              </span>
              <span>Klar Voice</span>
            </CardTitle>
            <Badge
              variant="outline"
              className={`gap-1.5 text-[11px] ${
                health.wyoming_stt_up
                  ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                  : "border-rose-500/35 bg-rose-500/10 text-rose-400"
              }`}
            >
              <span className={`size-1.5 rounded-full ${health.wyoming_stt_up ? "bg-emerald-500 animate-pulse" : "bg-rose-500"}`} />
              {health.wyoming_stt_up ? `Wyoming STT · ${health.wyoming_stt_addr || "10541"}` : "Offline"}
            </Badge>
            <Badge
              variant="outline"
              className={`text-[11px] ${
                health.ha_connected
                  ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                  : "text-muted-foreground"
              }`}
            >
              HA {health.ha_connected ? copy.connected : copy.disconnected}
            </Badge>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {onOpenVoicePeople ? (
              <Button variant="default" size="sm" type="button" onClick={onOpenVoicePeople}>
                <MicIcon className="size-3.5" />
                {copy.enrollVoice}
              </Button>
            ) : null}
            {onOpenVoiceSatellites ? (
              <Button variant="outline" size="sm" type="button" onClick={onOpenVoiceSatellites}>
                <RadioIcon className="size-3.5" />
                {copy.tabSatellites} ({health.satellites})
              </Button>
            ) : null}
            {onOpenVoiceSettings ? (
              <Button variant="ghost" size="sm" type="button" onClick={onOpenVoiceSettings}>
                <SettingsIcon className="size-3.5" />
                {copy.tabEngine}
              </Button>
            ) : null}
          </div>
        </div>
      </CardHeader>

      <CardContent className="flex flex-col gap-3.5">
        {health.onnx_compiled && downloadableMissing.length > 0 ? (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-primary/35 bg-primary/10 px-3.5 py-2.5 text-xs">
            <span className="flex items-center gap-2 font-medium text-foreground">
              <SparklesIcon className="size-4 text-primary shrink-0" />
              {copy.setupBannerTitle} ({downloadableMissing.length})
            </span>
            <Button type="button" size="sm" onClick={() => void downloadMissing()}>
              <DownloadIcon className="size-3.5" />
              {copy.downloadAvailable}
            </Button>
          </div>
        ) : null}

        <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
          {/* Last Recognized Speaker */}
          <div className="klar-voice-stat">
            <span className="klar-voice-stat-label">
              <ShieldCheckIcon className="size-3 text-primary" aria-hidden="true" />
              {copy.lastSpeaker}
            </span>
            {recent?.speaker?.name ? (
              <>
                <div className="flex items-center justify-between gap-2 pt-0.5">
                  <span className="inline-flex items-center gap-2 font-semibold text-sm text-foreground truncate">
                    <span
                      className="size-2.5 rounded-full shrink-0"
                      style={{ background: recent.speaker.color || "var(--primary)" }}
                    />
                    <span className="truncate">{recent.speaker.name}</span>
                  </span>
                  {recentScorePct != null ? <span className="mono text-xs font-semibold text-primary">{recentScorePct}%</span> : null}
                </div>
                {recentScorePct != null ? (
                  <div className="klar-kpi-meter" aria-hidden="true">
                    <span style={{ width: `${Math.min(100, recentScorePct)}%`, background: recent.speaker.color || "var(--brand)" }} />
                  </div>
                ) : null}
                <span className="text-[11px] text-muted-foreground truncate">{recent.satellite_name}</span>
              </>
            ) : (
              <span className="text-xs text-muted-foreground pt-1">{copy.noSpeakerYet}</span>
            )}
          </div>

          {/* Enrolled Voices & Sessions */}
          <button
            type="button"
            onClick={() => (onOpenVoicePeople ? onOpenVoicePeople() : onOpenConversations?.())}
            className="klar-voice-stat text-start cursor-pointer hover:border-primary/45 transition"
          >
            <span className="klar-voice-stat-label">
              <UsersIcon className="size-3 text-primary" aria-hidden="true" />
              {copy.enrolledVoices}
            </span>
            <div className="flex items-baseline justify-between gap-2 pt-0.5">
              <span className="mono text-lg font-semibold text-foreground">
                {health.enrolled_people}
                <span className="text-xs font-normal text-muted-foreground"> / {peopleTotal}</span>
              </span>
              {status ? (
                <span className="mono text-[11px] text-muted-foreground">
                  {status.sessions_count} {copy.tabSessions}
                </span>
              ) : null}
            </div>
            <div className="klar-kpi-meter" aria-hidden="true">
              <span className="is-brand" style={{ width: `${enrolledPct}%` }} />
            </div>
            <span className="text-[11px] text-muted-foreground">{copy.peopleTotal}</span>
          </button>

          {/* Audio Pipeline Capabilities */}
          <button
            type="button"
            onClick={() => onOpenVoiceSettings?.()}
            className="klar-voice-stat text-start cursor-pointer hover:border-primary/45 transition"
          >
            <span className="klar-voice-stat-label">
              <AudioLinesIcon className="size-3 text-primary" aria-hidden="true" />
              {copy.audioPipeline}
            </span>
            <div className="flex flex-wrap items-center gap-1.5 pt-1">
              <Badge variant={health.vad_backend === "silero_onnx" ? "secondary" : "outline"} className="text-[10px]">
                {vadLabel}
              </Badge>
              <Badge variant={health.voxlock_loaded ? "default" : "outline"} className="text-[10px]">
                {health.voxlock_loaded
                  ? `VoxLock${status?.voxlock_last_rtf ? ` ${status.voxlock_last_rtf.toFixed(2)}×` : " v2"}`
                  : "Wiener Trim"}
              </Badge>
              {settings ? (
                <Badge
                  variant="outline"
                  className={`text-[10px] ${settings.auto_asr_boost ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400" : ""}`}
                >
                  {settings.auto_asr_boost ? copy.asrBoostOn : copy.asrBoostOff}
                </Badge>
              ) : null}
            </div>
            <span className="mono text-[11px] text-muted-foreground truncate pt-0.5">
              {sttDisplayName || speakerModelLabel}
            </span>
          </button>
        </div>

        {/* 5-Stage Visual Audio Signal Pipeline Strip */}
        <div className="voice-pipeline-strip">
          <StagePill label={de ? "Eingang" : "Input"} value={`${health.satellites} ${copy.tabSatellites}`} active={health.wyoming_stt_up} />
          <ArrowRightIcon className="size-3 text-muted-foreground/60 shrink-0 hidden sm:block" aria-hidden="true" />
          <StagePill label="VAD" value={vadLabel} active={health.vad_backend === "silero_onnx"} />
          <ArrowRightIcon className="size-3 text-muted-foreground/60 shrink-0 hidden sm:block" aria-hidden="true" />
          <StagePill label={de ? "Sprecher" : "Speaker"} value={speakerModelLabel} active={anySpeakerModel} />
          <ArrowRightIcon className="size-3 text-muted-foreground/60 shrink-0 hidden sm:block" aria-hidden="true" />
          <StagePill
            label="Isolation"
            value={health.voxlock_loaded ? "VoxLock v2" : "Wiener Trim"}
            active={health.voxlock_loaded && (settings?.voice_isolation ?? true)}
          />
          <ArrowRightIcon className="size-3 text-muted-foreground/60 shrink-0 hidden sm:block" aria-hidden="true" />
          <StagePill
            label="Upstream STT"
            value={sttDisplayName || "—"}
            active={Boolean(sttDisplayName)}
          />
        </div>
      </CardContent>
    </Card>
  );
}

function StagePill({ label, value, active }: { label: string; value: string; active: boolean }) {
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
