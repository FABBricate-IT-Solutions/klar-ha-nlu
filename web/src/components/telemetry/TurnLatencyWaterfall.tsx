import { MicIcon, TimerIcon } from "lucide-react";
import type { SessionRecord } from "../voice/voiceApi";
import type { ConversationTurn } from "../../types";

export type LatencyStep = {
  id: string;
  label: string;
  ms: number;
  display: string;
  color: string;
};

function fmtMs(ms: number): string {
  if (ms < 1) return `${Math.max(1, Math.round(ms * 1000))} µs`;
  if (ms < 10) return `${ms.toFixed(1)} ms`;
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)} s`;
  return `${Math.round(ms)} ms`;
}

/**
 * Computes true post-speech system response stages (EOS / VAD wait → VoxLock → STT → Rust NLU → LLM).
 * Speaking time before the user finished talking is separated so the waterfall shows genuine system responsiveness.
 */
export function buildLatencySteps(
  turn?: ConversationTurn | null,
  session?: SessionRecord | null,
  locale = "en",
): LatencyStep[] {
  const de = locale.toLowerCase().startsWith("de");
  const steps: LatencyStep[] = [];

  if (session) {
    const isoMs = session.summary.isolated_by_voxlock ? session.summary.isolation_ms : 0;
    const vadSegs = session.summary.vad_segments || [];
    const lastSpeechEndMs = vadSegs.length > 0 ? Math.round((vadSegs[vadSegs.length - 1]?.[1] || 0) * 1000) : 0;
    const rawWallMs = session.summary.wall_ms || 0;
    // Subtract real-time human speaking period (0 -> last speech end) to isolate post-speech EOS + VAD latency.
    const postSpeechVoiceMs =
      lastSpeechEndMs > 0 && rawWallMs > lastSpeechEndMs
        ? Math.max(0, rawWallMs - lastSpeechEndMs - isoMs)
        : Math.max(0, rawWallMs - isoMs);

    if (postSpeechVoiceMs > 0) {
      steps.push({
        id: "voice",
        label: de ? "EOS / VAD" : "EOS / VAD",
        ms: postSpeechVoiceMs,
        display: fmtMs(postSpeechVoiceMs),
        color: "var(--cyan)",
      });
    }
    if (isoMs > 0) {
      steps.push({
        id: "voxlock",
        label: "VoxLock",
        ms: isoMs,
        display: fmtMs(isoMs),
        color: "#a855f7",
      });
    }
    if (session.stt_ms > 0) {
      steps.push({
        id: "stt",
        label: "STT",
        ms: session.stt_ms,
        display: fmtMs(session.stt_ms),
        color: "var(--brand)",
      });
    }
  }

  if (turn?.parse_us != null && turn.parse_us > 0) {
    const ms = turn.parse_us / 1000;
    steps.push({
      id: "nlu",
      label: "Rust NLU",
      ms,
      display: fmtMs(ms),
      color: "var(--high)",
    });
  }

  if (turn?.llm_ms != null && turn.llm_ms > 0) {
    const ttft = turn.llm_ttft_ms != null && turn.llm_ttft_ms > 0 && turn.llm_ttft_ms < turn.llm_ms ? turn.llm_ttft_ms : null;
    steps.push({
      id: "llm",
      label: turn.speech_source === "refine" ? "LLM Refine" : "LLM",
      ms: turn.llm_ms,
      display: ttft ? `${fmtMs(turn.llm_ms)} (TTFT ${fmtMs(ttft)})` : fmtMs(turn.llm_ms),
      color: "var(--medium)",
    });
  }

  if (turn?.tts_ms != null && turn.tts_ms > 0) {
    steps.push({
      id: "tts",
      label: "TTS",
      ms: turn.tts_ms,
      display: fmtMs(turn.tts_ms),
      color: "#38bdf8",
    });
  }

  return steps;
}

/**
 * End-to-end horizontal timing waterfall visualizing post-speech response latency
 * (EOS/VAD → VoxLock → STT → Rust NLU → LLM) alongside human speaking duration.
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
  const de = locale.toLowerCase().startsWith("de");
  const steps = buildLatencySteps(turn, session, locale);
  if (steps.length === 0) return null;

  const totalMs = steps.reduce((sum, s) => sum + s.ms, 0);
  const speechS = session?.summary.speech_s && session.summary.speech_s > 0 ? session.summary.speech_s : null;

  return (
    <div className={`klar-latency-waterfall ${compact ? "is-compact" : ""}`}>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
        <span className="inline-flex items-center gap-1.5 font-medium text-muted-foreground">
          <TimerIcon className="size-3 text-primary" aria-hidden="true" />
          <span>{de ? "Antwort-Latenz (nach Satzende)" : "Response latency (post-speech)"}</span>
          {speechS ? (
            <span className="mono inline-flex items-center gap-1 rounded-full border border-border/60 bg-background/70 px-1.5 py-px text-[10px] text-muted-foreground">
              <MicIcon className="size-2.5" aria-hidden="true" />
              {speechS.toFixed(2)} s {de ? "gesprochen" : "spoken"}
            </span>
          ) : null}
        </span>
        <span className="mono font-semibold text-foreground">
          {de ? "Reaktion" : "Response"} {fmtMs(totalMs)}
        </span>
      </div>

      <div className="klar-waterfall-bar" role="img" aria-label={steps.map((s) => `${s.label} ${s.display}`).join(", ")}>
        {steps.map((step) => {
          const share = totalMs > 0 ? Math.max(4, Math.round((step.ms / totalMs) * 100)) : 100 / steps.length;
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
