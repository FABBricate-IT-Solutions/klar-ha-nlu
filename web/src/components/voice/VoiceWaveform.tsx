import { PauseIcon, PlayIcon, SparklesIcon, Volume2Icon } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { voiceApi, type SessionRecord } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoiceWaveform({ session, copy }: { session: SessionRecord; copy: VoiceCopy }) {
  const waveGradId = `wave-${useId().replace(/:/g, "")}`;
  const [variant, setVariant] = useState<"raw" | "clean">(session.has_clean_audio ? "clean" : "raw");
  const [playing, setPlaying] = useState(false);
  const [progress, setProgress] = useState(0);
  const [resolvedSrc, setResolvedSrc] = useState<string | null>(null);
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const activeVariant = variant === "clean" && session.has_clean_audio ? "clean" : "raw";
  const directUrl = voiceApi.sessionAudioUrl(session.id, activeVariant);
  const peaks = activeVariant === "clean" && session.clean_peaks.length > 0 ? session.clean_peaks : session.raw_peaks;
  const totalDur = Math.max(
    0.1,
    activeVariant === "clean" ? session.summary.trimmed_speech_s || session.summary.audio_s : session.summary.audio_s,
  );

  useEffect(() => {
    const ctrl = new AbortController();
    let objectUrl: string | null = null;
    void voiceApi
      .fetchAuthorizedAudioUrl(directUrl, ctrl.signal)
      .then((blobUrl) => {
        if (ctrl.signal.aborted) {
          if (blobUrl) URL.revokeObjectURL(blobUrl);
          return;
        }
        objectUrl = blobUrl;
        setResolvedSrc(blobUrl);
      })
      .catch(() => {
        if (!ctrl.signal.aborted) setResolvedSrc(null);
      });
    return () => {
      ctrl.abort();
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [directUrl]);

  const switchVariant = (next: "raw" | "clean") => {
    const el = audioRef.current;
    if (el) {
      el.pause();
      el.currentTime = 0;
    }
    setPlaying(false);
    setProgress(0);
    setVariant(next);
  };

  const togglePlay = () => {
    const el = audioRef.current;
    if (!el) return;
    if (el.paused) {
      void el.play().then(() => setPlaying(true)).catch(() => setPlaying(false));
    } else {
      el.pause();
      setPlaying(false);
    }
  };

  const scrub = (ratio: number) => {
    const el = audioRef.current;
    const clamped = Math.max(0, Math.min(1, ratio));
    setProgress(clamped);
    if (el && Number.isFinite(el.duration) && el.duration > 0) {
      el.currentTime = clamped * el.duration;
    }
  };

  const pct = (sec: number) => `${Math.max(0, Math.min(100, (sec / Math.max(0.1, session.summary.audio_s)) * 100))}%`;
  const widthPct = (a: number, b: number) =>
    `${Math.max(0.5, Math.min(100, ((b - a) / Math.max(0.1, session.summary.audio_s)) * 100))}%`;

  return (
    <div className="flex flex-col gap-3 rounded-xl border border-border/70 bg-muted/20 p-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" variant="default" onClick={togglePlay}>
            {playing ? <PauseIcon className="size-3.5" /> : <PlayIcon className="size-3.5" />}
            <span>{playing ? "Pause" : "Play"}</span>
          </Button>
          <div className="inline-flex max-w-full flex-wrap rounded-lg border border-border/70 bg-background/70 p-0.5 text-xs">
            <button
              type="button"
              onClick={() => switchVariant("raw")}
              className={`rounded-md px-2.5 py-1 font-medium transition ${
                activeVariant === "raw"
                  ? "bg-primary text-primary-foreground shadow-xs"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              {copy.rawAudio} ({session.summary.audio_s.toFixed(1)}s)
            </button>
            {session.has_clean_audio ? (
              <button
                type="button"
                onClick={() => switchVariant("clean")}
                className={`rounded-md px-2.5 py-1 font-medium transition ${
                  activeVariant === "clean"
                    ? "bg-primary text-primary-foreground shadow-xs"
                    : "text-muted-foreground hover:text-foreground"
                }`}
              >
                {copy.cleanAudio} ({session.summary.trimmed_speech_s.toFixed(1)}s)
              </button>
            ) : null}
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
          <Volume2Icon className="size-3.5" />
          <span className="mono font-medium text-foreground/90">
            {(progress * totalDur).toFixed(1)}s / {totalDur.toFixed(1)}s
          </span>
          {session.summary.isolated_by_voxlock ? (
            <Badge variant="outline" className="border-primary/40 bg-primary/10 text-primary text-[11px]">
              <SparklesIcon className="size-3" />
              {copy.voxlockBadge} · {session.summary.isolation_ms}ms
            </Badge>
          ) : null}
        </div>
      </div>

      <audio
        ref={audioRef}
        src={resolvedSrc ?? directUrl}
        onTimeUpdate={(e) => {
          const el = e.currentTarget;
          if (Number.isFinite(el.duration) && el.duration > 0) setProgress(el.currentTime / el.duration);
        }}
        onEnded={() => {
          setPlaying(false);
          setProgress(0);
        }}
      >
        <track kind="captions" />
      </audio>

      <div
        role="slider"
        tabIndex={0}
        aria-label="Audio waveform"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(progress * 100)}
        className="relative h-24 w-full cursor-pointer overflow-hidden rounded-lg border border-border/60 bg-background/85 px-1.5 py-2.5 select-none"
        onClick={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          if (rect.width > 0) scrub((e.clientX - rect.left) / rect.width);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight") scrub(progress + 0.05);
          if (e.key === "ArrowLeft") scrub(progress - 0.05);
        }}
      >
        {/* Subtle centerline */}
        <div className="pointer-events-none absolute inset-x-0 top-1/2 h-px bg-border/50" />

        {/* VAD & Excised overlays (aligned to raw timeline) */}
        {activeVariant === "raw" ? (
          <div className="pointer-events-none absolute inset-0">
            {session.summary.kept_segments.map(([a, b], i) => (
              <div
                key={`k-${i}`}
                className="absolute top-0 bottom-0 bg-emerald-500/15"
                style={{ left: pct(a), width: widthPct(a, b) }}
              />
            ))}
            {session.summary.removed_segments.map(([a, b], i) => (
              <div
                key={`r-${i}`}
                className="absolute top-0 bottom-0 bg-rose-500/25 border-x border-rose-500/40"
                style={{ left: pct(a), width: widthPct(a, b) }}
              />
            ))}
          </div>
        ) : null}

        {/* Mirrored acoustic peak bars with luminous active gradient */}
        <svg viewBox={`0 0 ${Math.max(1, peaks.length)} 100`} preserveAspectRatio="none" className="relative h-full w-full">
          <defs>
            <linearGradient id={waveGradId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--primary)" stopOpacity={1} />
              <stop offset="50%" stopColor="var(--chart-2)" stopOpacity={0.95} />
              <stop offset="100%" stopColor="var(--primary)" stopOpacity={0.62} />
            </linearGradient>
          </defs>
          {peaks.map((pk, idx) => {
            const half = Math.max(3, Math.min(46, pk * 46));
            const active = idx / Math.max(1, peaks.length) <= progress;
            return (
              <g key={idx}>
                <rect
                  x={idx + 0.16}
                  y={50 - half}
                  width={0.68}
                  height={half}
                  rx={0.3}
                  fill={active ? `url(#${waveGradId})` : "currentColor"}
                  className={active ? "" : "text-muted-foreground/50"}
                />
                <rect
                  x={idx + 0.16}
                  y={50.6}
                  width={0.68}
                  height={half * 0.86}
                  rx={0.3}
                  fill={active ? `url(#${waveGradId})` : "currentColor"}
                  opacity={active ? 0.58 : 0.28}
                  className={active ? "" : "text-muted-foreground"}
                />
              </g>
            );
          })}
        </svg>

        {/* Playhead */}
        <div
          className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-primary shadow-[0_0_10px_var(--primary)]"
          style={{ left: `${progress * 100}%` }}
        />
      </div>

      {/* Time axis ticks */}
      <div className="flex items-center justify-between mono text-[10px] text-muted-foreground/75 px-0.5 -mt-1.5">
        <span>0.0s</span>
        <span>{(totalDur / 2).toFixed(1)}s</span>
        <span>{totalDur.toFixed(1)}s</span>
      </div>

      {/* Legend */}
      {activeVariant === "raw" ? (
        <div className="flex flex-wrap items-center gap-4 text-[11px] text-muted-foreground">
          <span className="inline-flex items-center gap-1.5">
            <span className="size-2.5 rounded-sm bg-emerald-500/45" /> {copy.targetSpeakerKept}
          </span>
          {session.summary.removed_segments.length > 0 ? (
            <span className="inline-flex items-center gap-1.5">
              <span className="size-2.5 rounded-sm bg-rose-500/50" /> {copy.excisedOther} ({session.summary.other_voice_removed_s.toFixed(2)}s)
            </span>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
