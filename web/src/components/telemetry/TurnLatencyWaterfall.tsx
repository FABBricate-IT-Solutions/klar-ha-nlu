import { TimerIcon } from "lucide-react";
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

export function buildLatencySteps(
  turn?: ConversationTurn | null,
  session?: SessionRecord | null,
  locale = "en",
): LatencyStep[] {
  const de = locale.toLowerCase().startsWith("de");
  const steps: LatencyStep[] = [];

  if (session) {
    const isoMs = session.summary.isolated_by_voxlock ? session.summary.isolation_ms : 0;
    const voiceOverhead = Math.max(0, (session.summary.wall_ms || 0) - isoMs);
    if (voiceOverhead > 0) {
      steps.push({
        id: "voice",
        label: de ? "Voice / VAD" : "Voice / VAD",
        ms: voiceOverhead,
        display: fmtMs(voiceOverhead),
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
    steps.push({
      id: "llm",
      label: turn.speech_source === "refine" ? "LLM Refine" : "LLM",
      ms: turn.llm_ms,
      display: fmtMs(turn.llm_ms),
      color: "var(--medium)",
    });
  }

  return steps;
}

/**
 * End-to-end horizontal timing waterfall visualizing every pipeline stage
 * (Voice/VAD → VoxLock → STT → Rust NLU → LLM) and total turn latency.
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

  return (
    <div className={`klar-latency-waterfall ${compact ? "is-compact" : ""}`}>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
        <span className="inline-flex items-center gap-1.5 font-medium text-muted-foreground">
          <TimerIcon className="size-3 text-primary" aria-hidden="true" />
          <span>{de ? "End-to-End Latenz" : "End-to-End Latency"}</span>
        </span>
        <span className="mono font-semibold text-foreground">
          {de ? "Gesamt" : "Total"} {fmtMs(totalMs)}
        </span>
      </div>

      <div className="klar-waterfall-bar" role="img" aria-label={steps.map((s) => `${s.label} ${s.display}`).join(", ")}>
        {steps.map((step) => {
          const share = totalMs > 0 ? Math.max(4, Math.round((step.ms / totalMs) * 100)) : 100 / steps.length;
          return (
            <span
              key={step.id}
              title={`${step.label}: ${step.display}`}
              style={{ flex: `${share} 1 0%`, background: step.color }}
            />
          );
        })}
      </div>

      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]">
        {steps.map((step) => (
          <span key={step.id} className="inline-flex items-center gap-1.5">
            <span className="size-2 rounded-full shrink-0" style={{ background: step.color }} />
            <span className="text-muted-foreground">{step.label}</span>
            <span className="mono font-medium text-foreground">{step.display}</span>
          </span>
        ))}
      </div>
    </div>
  );
}
