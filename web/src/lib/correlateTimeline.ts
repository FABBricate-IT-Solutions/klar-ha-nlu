import { journalHeard } from "../components/WhyDrawer";
import type { SessionRecord } from "../components/voice/voiceApi";
import type { ConversationTurn } from "../types";

export type UnifiedTimelineItem = {
  key: string;
  ts_ms: number;
  turn?: ConversationTurn;
  session?: SessionRecord;
};

function normText(s: string): string {
  return s
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s]/gu, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export function sampleMiniPeaks(peaks: number[], count: number): number[] {
  if (!peaks.length) return [];
  if (peaks.length <= count) return peaks;
  const out: number[] = [];
  for (let i = 0; i < count; i++) {
    const start = Math.floor((i * peaks.length) / count);
    const end = Math.max(start + 1, Math.floor(((i + 1) * peaks.length) / count));
    let max = 0;
    for (let j = start; j < end; j++) {
      if (peaks[j]! > max) max = peaks[j]!;
    }
    out.push(max);
  }
  return out;
}

/**
 * Merges Klar NLU conversation turns and Klar Voice audio sessions into a single
 * reverse-chronological timeline, pairing each voice recording with its matching NLU turn.
 */
export function mergeTurnsAndVoiceSessions(
  turns: ConversationTurn[],
  sessions: SessionRecord[],
): UnifiedTimelineItem[] {
  const usedSessions = new Set<string>();
  const items: UnifiedTimelineItem[] = [];

  for (let i = 0; i < turns.length; i++) {
    const turn = turns[i]!;
    const tMs = turn.ts_ms || 0;
    const tNorm = normText(journalHeard(turn));

    let best: SessionRecord | null = null;
    let bestDelta = Number.POSITIVE_INFINITY;

    for (const sess of sessions) {
      if (usedSessions.has(sess.id)) continue;
      const sMs = Math.round(sess.created_at * 1000);
      const delta = Math.abs(tMs - sMs);
      if (delta > 15_000) continue;
      const sNorm = normText(sess.transcript || "");
      const textMatch = Boolean(tNorm && sNorm && (tNorm === sNorm || tNorm.includes(sNorm) || sNorm.includes(tNorm)));
      if (textMatch) {
        if (delta < bestDelta) {
          best = sess;
          bestDelta = delta;
        }
      } else if (!best && delta <= 6_000 && !sess.summary.rejected) {
        best = sess;
        bestDelta = delta;
      }
    }

    if (best) usedSessions.add(best.id);
    items.push({
      key: `${turn.conversation_id}-${tMs}-${i}`,
      ts_ms: tMs || (best ? Math.round(best.created_at * 1000) : 0),
      turn,
      session: best ?? undefined,
    });
  }

  for (const sess of sessions) {
    if (usedSessions.has(sess.id)) continue;
    items.push({
      key: `voice-${sess.id}`,
      ts_ms: Math.round(sess.created_at * 1000),
      session: sess,
    });
  }

  return items.sort((a, b) => b.ts_ms - a.ts_ms);
}
