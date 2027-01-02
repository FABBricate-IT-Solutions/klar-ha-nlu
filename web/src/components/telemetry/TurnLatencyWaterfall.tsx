import { GitForkIcon, MicIcon, TimerIcon, Volume2Icon } from "lucide-react";
import { dictionaries, matchLocale } from "../../i18n";
import type { SessionRecord } from "../voice/voiceApi";
import type { ConversationTurn } from "../../types";

export type LatencyStep = {
  id: string;
  label: string;
  ms: number;
  startMs: number;
  lane: number;
  parallel?: boolean;
  display: string;
  color: string;
};

export type LatencyTimeline = {
  steps: LatencyStep[];
  wallMs: number;
  firstAudioMs: number | null;
  sequentialSumMs: number;
  parallelSavedMs: number;
  hasParallel: boolean;
  parallelDuringSpeech: boolean;
};

function fmtMs(ms: number): string {
  if (ms <= 0) return "0 ms";
  if (ms < 1) return `${Math.max(1, Math.round(ms * 1000))} µs`;
  if (ms < 10) return `${ms.toFixed(1)} ms`;
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)} s`;
  return `${Math.round(ms)} ms`;
}

/**
 * Computes post-speech response stages AND models concurrent/pipelined overlap truthfully:
 * - Streaming LLM (`llm_ttft_ms < llm_ms`) + pipelined TTS overlap concurrently on Lane 1 & Lane 2
 *   starting once the first sentence/token arrives (`llmStart + ttft`) instead of waiting sequentially.
 * - VoxLock / Voice-Match isolation running during or alongside EOS/STT is marked as parallel.
 */
export function buildLatencyTimeline(
  turn?: ConversationTurn | null,
  session?: SessionRecord | null,
  locale = "en",
): LatencyTimeline {
  const de = locale.toLowerCase().startsWith("de");
  const steps: LatencyStep[] = [];
  let cursor = 0;
  let parallelDuringSpeech = false;

  if (session) {
    const isoMs = session.summary.isolated_by_voxlock ? session.summary.isolation_ms : 0;
    const vadSegs = session.summary.vad_segments || [];
    const lastSpeechEndMs = vadSegs.length > 0 ? Math.round((vadSegs[vadSegs.length - 1]?.[1] || 0) * 1000) : 0;
    const rawWallMs = session.summary.wall_ms || 0;
    if ((session.summary.checks ?? 0) > 0 || session.summary.isolated_by_voxlock) {
      parallelDuringSpeech = true;
    }
    const postSpeechVoiceMs =
      session.summary.post_speech_eos_ms != null && session.summary.post_speech_eos_ms >= 0
        ? session.summary.post_speech_eos_ms
        : lastSpeechEndMs > 0 && rawWallMs > lastSpeechEndMs
          ? Math.max(0, rawWallMs - lastSpeechEndMs - isoMs)
          : Math.max(0, rawWallMs - isoMs);

    if (postSpeechVoiceMs > 0) {
      steps.push({
        id: "voice",
        label: "EOS / VAD",
        ms: postSpeechVoiceMs,
        startMs: cursor,
        lane: 0,
        display: fmtMs(postSpeechVoiceMs),
        color: "var(--cyan)",
      });
      cursor += postSpeechVoiceMs;
    }
    if (isoMs > 0) {
      // VoxLock isolates audio in parallel with trailing EOS settle when both exist.
      const isoStart = postSpeechVoiceMs > 0 ? Math.max(0, cursor - Math.min(isoMs, postSpeechVoiceMs)) : cursor;
      const overlapped = isoStart < cursor;
      steps.push({
        id: "voxlock",
        label: "VoxLock",
        ms: isoMs,
        startMs: isoStart,
        lane: overlapped ? 1 : 0,
        parallel: overlapped,
        display: fmtMs(isoMs),
        color: "#a855f7",
      });
      cursor = Math.max(cursor, isoStart + isoMs);
    }
    const sttOverlapMs =
      session.summary.stt_overlap_ms != null && session.summary.stt_overlap_ms > 0
        ? session.summary.stt_overlap_ms
        : 0;
    const isSpeculativeStt = Boolean(session.summary.stt_speculative || sttOverlapMs > 0);
    if (isSpeculativeStt) {
      parallelDuringSpeech = true;
    }

    if (sttOverlapMs > 0) {
      const effectiveOverlap = postSpeechVoiceMs > 0 ? Math.min(sttOverlapMs, postSpeechVoiceMs) : 0;
      const sttStart = Math.max(0, cursor - effectiveOverlap);
      const sttPostEosMs = Math.max(0, session.stt_ms);
      const sttTotalMs = effectiveOverlap + sttPostEosMs;
      const overlapped = effectiveOverlap > 0;
      steps.push({
        id: "stt",
        label: overlapped ? "STT (parallel)" : "STT (live)",
        ms: sttTotalMs,
        startMs: sttStart,
        lane: overlapped ? 1 : 0,
        parallel: overlapped,
        display: overlapped
          ? de
            ? `${fmtMs(sttPostEosMs)} (${fmtMs(effectiveOverlap)} im EOS)`
            : `${fmtMs(sttPostEosMs)} (${fmtMs(effectiveOverlap)} in EOS)`
          : fmtMs(sttPostEosMs),
        color: "var(--brand)",
      });
      cursor = Math.max(cursor, sttStart + sttTotalMs);
    } else if (session.stt_ms > 0) {
      steps.push({
        id: "stt",
        label: isSpeculativeStt ? "STT (live)" : "STT",
        ms: session.stt_ms,
        startMs: cursor,
        lane: 0,
        display: fmtMs(session.stt_ms),
        color: "var(--brand)",
      });
      cursor += session.stt_ms;
    }
  }

  if (turn?.parse_us != null && turn.parse_us > 0) {
    const ms = turn.parse_us / 1000;
    steps.push({
      id: "nlu",
      label: "Rust NLU",
      ms,
      startMs: cursor,
      lane: 0,
      display: fmtMs(ms),
      color: "var(--high)",
    });
    cursor += ms;
  }

  const realTtsLatencyMs =
    turn?.tts_ttfb_ms != null && turn.tts_ttfb_ms > 0
      ? turn.tts_ttfb_ms
      : turn?.tts_synth_ms != null && turn.tts_synth_ms > 0
        ? turn.tts_synth_ms
        : turn?.tts_ms != null && turn.tts_ms > 0
          ? turn.tts_ms
          : null;
  const hasRealTtsSynth = Boolean((turn?.tts_ttfb_ms && turn.tts_ttfb_ms > 0) || (turn?.tts_synth_ms && turn.tts_synth_ms > 0));

  let llmStart = cursor;
  let llmTtft: number | null = null;
  if (turn?.llm_ms != null && turn.llm_ms > 0) {
    llmStart = cursor;
    llmTtft =
      turn.llm_ttft_ms != null && turn.llm_ttft_ms > 0 && turn.llm_ttft_ms < turn.llm_ms
        ? turn.llm_ttft_ms
        : null;
    steps.push({
      id: "llm",
      label: turn.speech_source === "refine" ? "LLM Refine" : "LLM",
      ms: turn.llm_ms,
      startMs: llmStart,
      lane: 0,
      parallel: Boolean(llmTtft && realTtsLatencyMs && realTtsLatencyMs > 0),
      display: llmTtft ? `${fmtMs(turn.llm_ms)} (TTFT ${fmtMs(llmTtft)})` : fmtMs(turn.llm_ms),
      color: "var(--medium)",
    });
    cursor += turn.llm_ms;
  }

  if (realTtsLatencyMs != null && realTtsLatencyMs > 0) {
    // When LLM streams (valid TTFT < total LLM duration), sentence-pipelined TTS overlaps concurrently
    // on Lane 1 starting after the first token/clause instead of blocking sequentially after full LLM completion.
    const canPipeline = llmTtft !== null && turn?.llm_ms != null && turn.llm_ms - llmTtft >= 30;
    const ttsStart = canPipeline ? llmStart + (llmTtft ?? 0) : cursor;
    const ttsDisplay =
      turn?.tts_ttfb_ms && turn.tts_ttfb_ms > 0
        ? turn.tts_synth_ms && turn.tts_synth_ms > turn.tts_ttfb_ms + 5
          ? `${fmtMs(turn.tts_ttfb_ms)} TTFB (${fmtMs(turn.tts_synth_ms)})`
          : `${fmtMs(turn.tts_ttfb_ms)} TTFB`
        : fmtMs(realTtsLatencyMs);
    steps.push({
      id: "tts",
      label: canPipeline ? (de ? "TTS (parallel)" : "TTS (pipelined)") : hasRealTtsSynth ? "TTS" : "TTS / Audio",
      ms: realTtsLatencyMs,
      startMs: ttsStart,
      lane: canPipeline ? 1 : 0,
      parallel: canPipeline,
      display: ttsDisplay,
      color: "#38bdf8",
    });
  }

  const sequentialSumMs = steps.reduce((sum, s) => sum + s.ms, 0);
  const wallMs = steps.reduce((mx, s) => Math.max(mx, s.startMs + s.ms), 0);
  const ttsStep = steps.find((s) => s.id === "tts");
  const firstAudioMs = ttsStep ? ttsStep.startMs + ttsStep.ms : null;
  const parallelSavedMs = Math.max(0, sequentialSumMs - wallMs);
  const hasParallel = steps.some((s) => s.lane > 0);

  return { steps, wallMs, firstAudioMs, sequentialSumMs, parallelSavedMs, hasParallel, parallelDuringSpeech };
}

export function buildLatencySteps(
  turn?: ConversationTurn | null,
  session?: SessionRecord | null,
  locale = "en",
): LatencyStep[] {
  return buildLatencyTimeline(turn, session, locale).steps;
}

/**
 * End-to-end Gantt latency waterfall visualizing both sequential and parallel/pipelined execution lanes.
 */
export function TurnLatencyWaterfall({
  turn,
  session,
  locale,
  compact = false,
}: {
  turn?: ConversationTurn | null;
  session?: SessionRecord | null;
  locale: string;
  compact?: boolean;
}) {
  const msg = dictionaries[matchLocale(locale) || "en"] ?? dictionaries.en;
  const timeline = buildLatencyTimeline(turn, session, locale);
  if (timeline.steps.length === 0) return null;

  const { steps, wallMs, firstAudioMs, parallelSavedMs, hasParallel, parallelDuringSpeech } = timeline;
  const hasEarlierFirstWord = firstAudioMs != null && firstAudioMs > 0 && wallMs - firstAudioMs >= 40;
  const speechS = session?.summary.speech_s && session.summary.speech_s > 0 ? session.summary.speech_s : null;
  const playbackMs =
    turn?.tts_ms != null && turn.tts_ms > 0 && ((turn.tts_ttfb_ms ?? 0) > 0 || (turn.tts_synth_ms ?? 0) > 0)
      ? turn.tts_ms
      : null;
  const laneCount = hasParallel ? 2 : 1;

  return (
    <div className={`klar-latency-waterfall ${compact ? "is-compact" : ""}`}>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
        <span className="inline-flex flex-wrap items-center gap-1.5 font-medium text-muted-foreground">
          <TimerIcon className="size-3 text-primary" aria-hidden="true" />
          <span>{msg.voiceLatencyPostSpeech}</span>
          {speechS ? (
            <span className="mono inline-flex items-center gap-1 rounded-full border border-border/60 bg-background/70 px-1.5 py-px text-[10px] text-muted-foreground">
              <MicIcon className="size-2.5" aria-hidden="true" />
              <span>{`${speechS.toFixed(2)} s ${msg.voiceLatencySpoken}`}</span>
            </span>
          ) : null}
          {playbackMs ? (
            <span className="mono inline-flex items-center gap-1 rounded-full border border-sky-500/35 bg-sky-500/10 px-1.5 py-px text-[10px] text-sky-300">
              <Volume2Icon className="size-2.5" aria-hidden="true" />
              <span>{`${fmtMs(playbackMs)} ${msg.voiceLatencyPlayback}`}</span>
            </span>
          ) : null}
          {hasParallel && parallelSavedMs >= 10 ? (
            <span className="mono inline-flex items-center gap-1 rounded-full border border-emerald-500/40 bg-emerald-500/10 px-1.5 py-px text-[10px] text-emerald-300">
              <GitForkIcon className="size-2.5" aria-hidden="true" />
              {`${msg.voiceLatencyParallel} −${fmtMs(parallelSavedMs)}`}
            </span>
          ) : parallelDuringSpeech ? (
            <span className="mono inline-flex items-center gap-1 rounded-full border border-cyan-500/35 bg-cyan-500/10 px-1.5 py-px text-[10px] text-cyan-300">
              <GitForkIcon className="size-2.5" aria-hidden="true" />
              {`Voice-Match ${msg.voiceLatencyParallel.toLowerCase()}`}
            </span>
          ) : null}
        </span>
        {hasEarlierFirstWord ? (
          <span className="mono inline-flex items-center gap-1.5 font-semibold text-foreground">
            <span className="text-sky-300">
              {msg.voiceLatencyFirstWord} {fmtMs(firstAudioMs)}
            </span>
            <span className="font-normal text-muted-foreground">
              · {msg.voiceLatencyTotal} {fmtMs(wallMs)}
            </span>
          </span>
        ) : (
          <span className="mono font-semibold text-foreground">
            {msg.voiceLatencyResponse} {fmtMs(wallMs)}
          </span>
        )}
      </div>

      {hasParallel ? (
        <div
          className="flex flex-col gap-1 py-0.5"
          role="img"
          aria-label={steps.map((s) => `${s.label} ${s.display}`).join(", ")}
        >
          {Array.from({ length: laneCount }, (_, laneIdx) => {
            const laneSteps = steps.filter((s) => s.lane === laneIdx);
            return (
              <div key={laneIdx} className="relative h-2.5 w-full overflow-hidden rounded-full bg-muted/40">
                {laneSteps.map((step) => {
                  const leftPct = wallMs > 0 ? Math.min(96, (step.startMs / wallMs) * 100) : 0;
                  const widthPct = wallMs > 0 ? Math.max(3, Math.min(100 - leftPct, (step.ms / wallMs) * 100)) : 100;
                  return (
                    <div
                      key={step.id}
                      className="absolute top-0 bottom-0 rounded-full transition-all"
                      style={{ left: `${leftPct}%`, width: `${widthPct}%`, background: step.color }}
                      title={`${step.label}: ${step.display} (t+${fmtMs(step.startMs)})`}
                    />
                  );
                })}
              </div>
            );
          })}
        </div>
      ) : (
        <div className="klar-waterfall-bar" role="img" aria-label={steps.map((s) => `${s.label} ${s.display}`).join(", ")}>
          {steps.map((step) => {
            const share = wallMs > 0 ? Math.max(4, Math.round((step.ms / wallMs) * 100)) : 100 / steps.length;
            return (
              <div
                key={step.id}
                className="klar-waterfall-seg"
                style={{ width: `${share}%`, background: step.color }}
                title={`${step.label}: ${step.display}`}
              />
            );
          })}
        </div>
      )}

      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]">
        {steps.map((step) => (
          <span key={step.id} className="inline-flex items-center gap-1.5">
            <span className="size-2 rounded-full shrink-0" style={{ background: step.color }} aria-hidden="true" />
            <span className="text-muted-foreground">{step.label}</span>
            <span className="mono font-medium text-foreground">{step.display}</span>
          </span>
        ))}
      </div>
    </div>
  );
}
