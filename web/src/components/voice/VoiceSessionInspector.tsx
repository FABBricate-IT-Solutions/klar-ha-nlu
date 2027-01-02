import { FlaskConicalIcon, SparklesIcon, Trash2Icon, UserPlusIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { VoiceWaveform } from "./VoiceWaveform";
import {
  voiceApi,
  type PersonSummary,
  type SessionRecord,
  type VoiceMatchSummary,
  type VoiceSettings,
} from "./voiceApi";
import { voiceCopy } from "./voiceCopy";

export function VoiceSessionInspector({
  session,
  people,
  settings,
  locale,
  onChanged,
}: {
  session: SessionRecord;
  people: PersonSummary[];
  settings?: VoiceSettings;
  locale: string;
  onChanged: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const copy = voiceCopy(locale);
  const isLight = settings?.speaker_model === "light";
  const [assignPerson, setAssignPerson] = useState("");
  const defaultRecThr = isLight
    ? (settings?.recognition_threshold_light ?? 0.4)
    : (settings?.recognition_threshold_accurate ?? 0.5);
  const defaultOtherThr = isLight
    ? (settings?.other_voice_threshold_light ?? 0.26)
    : (settings?.other_voice_threshold_accurate ?? 0.29);
  const [recThrOverride, setRecThrOverride] = useState<number | null>(null);
  const [otherThrOverride, setOtherThrOverride] = useState<number | null>(null);
  const recThr = recThrOverride ?? defaultRecThr;
  const otherThr = otherThrOverride ?? defaultOtherThr;
  const setRecThr = (v: number) => setRecThrOverride(v);
  const setOtherThr = (v: number) => setOtherThrOverride(v);
  const [chimeCutMs, setChimeCutMs] = useState<number | null>(null);
  const [replay, setReplay] = useState<VoiceMatchSummary | null>(null);
  const [replaying, setReplaying] = useState(false);
  const [applyingThr, setApplyingThr] = useState(false);

  const summary = replay ?? session.summary;

  const assign = async () => {
    if (!assignPerson) return;
    try {
      await voiceApi.assignSession(session.id, assignPerson, true);
      toast.success(copy.enrollmentSaved);
      onChanged();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const runReplay = async () => {
    setReplaying(true);
    try {
      const res = await voiceApi.replaySession(session.id, {
        recognition_threshold: recThr,
        other_voice_threshold: otherThr,
        ...(chimeCutMs !== null ? { chime_cut_ms: chimeCutMs } : {}),
      });
      setReplay(res.summary);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setReplaying(false);
    }
  };

  const applyThresholds = async () => {
    setApplyingThr(true);
    try {
      const patch: Partial<VoiceSettings> = isLight
        ? { recognition_threshold_light: recThr, other_voice_threshold_light: otherThr }
        : { recognition_threshold_accurate: recThr, other_voice_threshold_accurate: otherThr };
      await voiceApi.patchSettings(patch);
      toast.success(copy.saved);
      onChanged();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setApplyingThr(false);
    }
  };

  const applyToSatellite = async () => {
    if (!session.satellite_id || session.satellite_id === "assist_satellite.default") return;
    setApplyingThr(true);
    try {
      await voiceApi.patchSatellite(session.satellite_id, {
        recognition_threshold_override: recThr,
        other_voice_threshold_override: otherThr,
        ...(chimeCutMs !== null ? { chime_cut_ms: chimeCutMs } : {}),
      });
      toast.success(copy.saved);
      onChanged();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setApplyingThr(false);
    }
  };

  const remove = async () => {
    try {
      await voiceApi.deleteSession(session.id);
      onChanged();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="flex flex-col gap-3 rounded-xl border border-primary/25 bg-background/60 p-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div className="flex flex-wrap items-center gap-1.5 text-muted-foreground">
          <span className="font-medium text-foreground">{session.satellite_name}</span>
          <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">STT {session.stt_ms} ms</span>
          <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">Wall {summary.wall_ms} ms</span>
          <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">
            {de ? "Sprache" : "Speech"} {summary.speech_s.toFixed(1)} s
          </span>
          <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">{summary.model}</span>
          {summary.isolated_by_voxlock ? (
            <Badge variant="secondary" className="text-[10px]">
              <SparklesIcon className="size-3" />
              VoxLock · {summary.isolation_ms} ms
            </Badge>
          ) : null}
        </div>
        <Button type="button" size="icon-sm" variant="ghost" onClick={() => void remove()} aria-label="Delete session">
          <Trash2Icon className="size-3.5 text-muted-foreground" />
        </Button>
      </div>

      <VoiceWaveform key={session.id} session={replay ? { ...session, summary: replay } : session} copy={copy} />

      {summary.rejected && summary.reject_reason ? (
        <div className="rounded-lg border border-rose-500/35 bg-rose-500/10 px-3 py-1.5 text-xs text-rose-300">
          {summary.reject_reason}
        </div>
      ) : null}

      {summary.timeline.length > 0 ? (
        <div className="klar-event-trace">
          {summary.timeline.slice(0, 10).map((ev, idx) => (
            <span key={`${ev.kind}-${ev.t}-${idx}`} className="klar-event-pill">
              <span className="mono text-primary">{ev.t.toFixed(2)}s</span>
              <span>{ev.kind.replace(/_/g, " ")}</span>
              {ev.score != null ? <span className="mono text-muted-foreground">{Math.round(ev.score * 100)}%</span> : null}
            </span>
          ))}
        </div>
      ) : null}

      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        <div className="rounded-lg border border-border/60 bg-muted/15 p-3">
          <div className="mb-2 flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
            <UserPlusIcon className="size-3.5 text-primary" />
            {copy.assignTitle}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              className="voice-select rounded-md border border-input bg-background text-xs min-w-[160px] flex-1"
              value={assignPerson}
              onChange={(e) => setAssignPerson(e.target.value)}
            >
              <option value="">{copy.assignPlaceholder}</option>
              {people.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
            <Button type="button" size="sm" disabled={!assignPerson} onClick={() => void assign()}>
              {copy.assignBtn}
            </Button>
          </div>
        </div>

        <div className="rounded-lg border border-border/60 bg-muted/15 p-3">
          <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
            <span className="flex items-center gap-1.5 text-xs font-medium">
              <FlaskConicalIcon className="size-3.5 text-primary" />
              {copy.replayTitle}
            </span>
            <div className="flex flex-wrap gap-1.5">
              <Button type="button" size="sm" variant="secondary" disabled={replaying} onClick={() => void runReplay()}>
                {replaying ? "…" : copy.replayRun}
              </Button>
              {session.satellite_id && session.satellite_id !== "assist_satellite.default" ? (
                <Button type="button" size="sm" variant="outline" disabled={applyingThr} onClick={() => void applyToSatellite()}>
                  {copy.applyToSatellite}
                </Button>
              ) : null}
              <Button type="button" size="sm" variant="outline" disabled={applyingThr} onClick={() => void applyThresholds()}>
                {copy.applyThresholds}
              </Button>
            </div>
          </div>
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3 text-xs">
            <div className="flex flex-col gap-1">
              <div className="flex items-center justify-between gap-2">
                <span className="text-muted-foreground">{copy.replayRecThr}</span>
                <span className="mono font-medium">{recThr.toFixed(2)}</span>
              </div>
              <input type="range" min={0.1} max={0.95} step={0.01} value={recThr} onChange={(e) => setRecThr(Number(e.target.value))} />
            </div>
            <div className="flex flex-col gap-1">
              <div className="flex items-center justify-between gap-2">
                <span className="text-muted-foreground">{copy.replayOtherThr}</span>
                <span className="mono font-medium">{otherThr.toFixed(2)}</span>
              </div>
              <input type="range" min={0.05} max={0.85} step={0.01} value={otherThr} onChange={(e) => setOtherThr(Number(e.target.value))} />
            </div>
            <div className="flex flex-col gap-1">
              <div className="flex items-center justify-between gap-2">
                <span className="text-muted-foreground">{copy.chimeCutLabel}</span>
                <span className="mono font-medium">
                  {chimeCutMs === null ? copy.chimeCutAuto : chimeCutMs === 0 ? "0 ms" : `${chimeCutMs} ms`}
                </span>
              </div>
              <input
                type="range"
                aria-label={copy.chimeCutLabel}
                min={0}
                max={2000}
                step={10}
                value={chimeCutMs ?? 0}
                onChange={(e) => setChimeCutMs(Number(e.target.value))}
              />
            </div>
          </div>
          {replay ? (
            <div className="mt-2.5 flex flex-wrap items-center gap-2 rounded-md border border-border/70 bg-background/70 px-2.5 py-1.5 text-xs">
              <Badge
                variant="outline"
                className={
                  replay.rejected
                    ? "border-rose-500/40 bg-rose-500/10 text-rose-400"
                    : "border-emerald-500/40 bg-emerald-500/10 text-emerald-400"
                }
              >
                {replay.rejected ? copy.rejectedBadge : replay.speaker?.name || copy.unknownSpeaker}
              </Badge>
              {replay.speaker?.score != null ? <span className="mono font-medium">{Math.round(replay.speaker.score * 100)}%</span> : null}
              <span className="mono text-muted-foreground">{replay.trimmed_speech_s.toFixed(2)}s</span>
              <span className="mono text-muted-foreground">{replay.wall_ms} ms</span>
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
