import { ArrowRightIcon, AudioLinesIcon, MicIcon, RadioIcon, SparklesIcon, UsersIcon } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import type { VoiceHealthSummary } from "../../api";
import type { Messages } from "../../i18n";

export function DashboardVoiceCard({
  voiceHealth,
  locale,
  t,
  onOpenVoice,
  onOpenVoicePeople,
}: {
  voiceHealth: VoiceHealthSummary;
  locale: string;
  t: Messages;
  onOpenVoice: () => void;
  onOpenVoicePeople?: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const vadLabel = voiceHealth.vad_backend === "silero_onnx" ? "Silero VAD" : "RMS VAD";
  const pipelineValue = voiceHealth.voxlock_loaded
    ? "VoxLock v2"
    : voiceHealth.onnx_compiled
      ? vadLabel
      : "Passthrough";

  return (
    <Card className="klar-surface-card klar-voice-home-card">
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <CardTitle className="flex items-center gap-2 text-base">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <AudioLinesIcon className="size-4" />
            </span>
            <span>Klar Voice</span>
          </CardTitle>
          <div className="flex flex-wrap items-center gap-1.5">
            <Badge
              variant={voiceHealth.wyoming_stt_up ? "secondary" : "outline"}
              className={`gap-1.5 text-[11px] ${
                voiceHealth.wyoming_stt_up
                  ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                  : "text-muted-foreground"
              }`}
            >
              <span
                className={`size-1.5 rounded-full ${
                  voiceHealth.wyoming_stt_up ? "bg-emerald-500 animate-pulse" : "bg-rose-500"
                }`}
              />
              {voiceHealth.wyoming_stt_up ? "Wyoming STT" : "Offline"}
            </Badge>
            <Badge
              variant="outline"
              className={`text-[11px] ${
                voiceHealth.ha_connected
                  ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                  : "text-muted-foreground"
              }`}
            >
              HA {voiceHealth.ha_connected ? (de ? "Verbunden" : "Online") : (de ? "Getrennt" : "Offline")}
            </Badge>
          </div>
        </div>
      </CardHeader>

      <CardContent className="flex flex-col gap-3">
        <div className="grid grid-cols-3 gap-2">
          <div className="klar-voice-stat">
            <span className="klar-voice-stat-label">
              <UsersIcon className="size-3" aria-hidden="true" />
              {de ? "Stimmen" : "Voices"}
            </span>
            <span className="klar-voice-stat-value mono">{voiceHealth.enrolled_people}</span>
          </div>
          <div className="klar-voice-stat">
            <span className="klar-voice-stat-label">
              <RadioIcon className="size-3" aria-hidden="true" />
              {de ? "Satelliten" : "Satellites"}
            </span>
            <span className="klar-voice-stat-value mono">{voiceHealth.satellites}</span>
          </div>
          <div className="klar-voice-stat">
            <span className="klar-voice-stat-label">
              <SparklesIcon className="size-3" aria-hidden="true" />
              Pipeline
            </span>
            <span className="klar-voice-stat-value text-xs truncate">{pipelineValue}</span>
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
          {onOpenVoicePeople ? (
            <Button variant="ghost" size="sm" type="button" onClick={onOpenVoicePeople}>
              <MicIcon className="size-3.5" />
              {de ? "Stimme trainieren" : "Enroll voice"}
            </Button>
          ) : (
            <span />
          )}
          <Button variant="outline" size="sm" type="button" onClick={onOpenVoice}>
            {t.voice}
            <ArrowRightIcon className="size-3.5" />
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
