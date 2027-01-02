import {
  AudioLinesIcon,
  CornerDownRightIcon,
  PenLineIcon,
  ShieldAlertIcon,
  ShieldBanIcon,
  ShieldCheckIcon,
  SparklesIcon,
  ZapIcon,
} from "lucide-react";
import { lazy, Suspense } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { DecisionBadge } from "./DecisionBadge";
import { lotseCopy } from "./lotse/lotseCopy";
import { askLotse } from "./lotse/lotseAsk";
import { MarkWrong } from "./MarkWrong";
import { canTeachFromMiss, TeachFromMiss, teachIntentFromNames } from "./TeachFromMiss";
import { TurnLatencyWaterfall } from "./telemetry/TurnLatencyWaterfall";
import { canJournalReplay, journalHeard, whyThisBand } from "./WhyDrawer";
import type { PersonSummary, VoiceSettings } from "./voice/voiceApi";
import type { Messages } from "../i18n";
import { sampleMiniPeaks, type UnifiedTimelineItem } from "../lib/correlateTimeline";
import type { ConversationTurn, RefineBand } from "../types";
import { refineBandLabel } from "../lib/refineBand";

const VoiceSessionInspector = lazy(async () => {
  const mod = await import("./voice/VoiceSessionInspector");
  return { default: mod.VoiceSessionInspector };
});

function turnRefineBand(raw: string | null | undefined): RefineBand | null {
  switch (raw) {
    case "status":
    case "command":
    case "prompt":
    case "reject":
      return raw;
    default:
      return null;
  }
}

function timeOnly(tsMs: number, locale: string | undefined): string {
  return tsMs ? new Date(tsMs).toLocaleTimeString(locale) : "";
}

function decisionNodeColor(decision: string): string {
  if (decision === "execute") return "var(--high)";
  if (decision === "confirm") return "var(--brand)";
  if (decision === "clarify") return "var(--medium)";
  if (decision === "reject" || decision === "error") return "var(--danger)";
  return "var(--cyan)";
}

export function ConversationTimelineRow({
  item,
  t,
  locale,
  expanded,
  highlighted = false,
  isFollowUp = false,
  voicePeople,
  voiceSettings,
  onToggleAudio,
  onOpenWhy,
  onFormatReply,
  onReplay,
  onTeach,
  onVoiceChanged,
}: {
  item: UnifiedTimelineItem;
  t: Messages;
  locale: string;
  expanded: boolean;
  highlighted?: boolean;
  isFollowUp?: boolean;
  voicePeople: PersonSummary[];
  voiceSettings?: VoiceSettings;
  onToggleAudio: (sessionId: string) => void;
  onOpenWhy: (turn: ConversationTurn) => void;
  onFormatReply?: (turn: ConversationTurn) => void;
  onReplay: (text: string) => void;
  onTeach?: (heard: string) => void;
  onVoiceChanged: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const lCopy = lotseCopy(locale);
  const { turn, session } = item;
  const heard = turn ? journalHeard(turn) : session?.transcript || "";
  const refineBand = turn ? turnRefineBand(turn.refine_band) : null;
  const when = timeOnly(item.ts_ms, locale);
  const dec = turn?.decision ?? (session?.summary.rejected ? "reject" : "chat");
  const accent = decisionNodeColor(dec);
  const spkName = turn?.speaker_name || session?.summary.speaker?.name || "";
  const spkColor = turn?.speaker_color || session?.summary.speaker?.color || "";
  const spkScore = turn?.speaker_score ?? session?.summary.speaker?.score ?? null;
  const miniBars = session
    ? sampleMiniPeaks(session.clean_peaks.length ? session.clean_peaks : session.raw_peaks, 34)
    : [];
  const kvCached = turn?.kv_cached_tokens ?? 0;
  const kvPrompt = turn?.kv_prompt_tokens ?? 0;
  const kvHitPct = kvCached > 0 && kvPrompt > 0 ? Math.min(99, Math.round((kvCached / kvPrompt) * 100)) : null;
  const toolCalls = turn?.tool_calls ?? [];

  return (
    <div className={`klar-timeline-item${isFollowUp ? " is-followup" : ""}`} data-turn-key={item.key}>
      <span
        className="klar-timeline-node"
        style={{ background: accent, boxShadow: `0 0 0 4px color-mix(in srgb, ${accent} 18%, transparent)` }}
        aria-hidden="true"
      />
      <Card
        className={`klar-surface-card klar-timeline-card flex-1 min-w-0 py-0${expanded ? " border-primary/50" : ""}${highlighted ? " is-jump-target" : ""}`}
        style={spkColor ? { borderInlineStartColor: spkColor, borderInlineStartWidth: "3px" } : undefined}
      >
        <CardContent className="grid min-w-0 gap-2.5 py-3.5">
          <div className="conv-head">
            <div className="flex flex-wrap items-center gap-1.5 sm:gap-2">
              <h2 className="mono text-xs font-medium text-muted-foreground tabular m-0">{when || dec}</h2>
              {turn ? (
                <DecisionBadge decision={turn.decision} />
              ) : (
                <Badge variant={session?.summary.rejected ? "destructive" : "secondary"} className="text-[11px]">
                  {session?.summary.rejected ? (de ? "Abgelehnt" : "Rejected") : "Klar Voice"}
                </Badge>
              )}
              {spkName ? (
                <span className="chip inline-flex items-center gap-1.5">
                  <span className="size-2 rounded-full" style={{ background: spkColor || "var(--primary)" }} />
                  {spkName}
                  {spkScore != null ? ` ${Math.round(spkScore * 100)}%` : ""}
                </span>
              ) : null}
              {isFollowUp ? (
                <span className="klar-followup-pill" title={de ? "Direkte Anschlussfrage im Personen-Kontext" : "Follow-up in this person's isolated context"}>
                  <CornerDownRightIcon className="size-2.5" aria-hidden="true" />
                  {de ? "Folgefrage" : "Follow-up"}
                </span>
              ) : null}
              {kvCached > 0 ? (
                <span
                  className="klar-kv-hit-chip mono"
                  title={
                    de
                      ? `Per-Person KV-Slot (${turn?.kv_slot || "slot"}): ${kvCached} von ${kvPrompt || kvCached} Prefix-Tokens direkt wiederverwendet`
                      : `Per-person KV slot (${turn?.kv_slot || "slot"}): reused ${kvCached} of ${kvPrompt || kvCached} prefix tokens`
                  }
                >
                  <ZapIcon className="size-2.5" aria-hidden="true" />
                  KV {kvCached}
                  {kvHitPct !== null ? ` (${kvHitPct}%)` : ""}
                </span>
              ) : null}
              {turn?.preferred_area ? (
                <span className="chip">{t.heardIn}: {turn.preferred_area}</span>
              ) : session?.satellite_name ? (
                <span className="chip">{session.satellite_name}</span>
              ) : null}
              {session?.summary.isolated_by_voxlock ? (
                <Badge variant="secondary" className="text-[10px]">VoxLock</Badge>
              ) : null}
              {session ? (
                <span className="mono text-[11px] text-muted-foreground">STT {session.stt_ms} ms</span>
              ) : null}
            </div>
            <div className="flex flex-wrap gap-1">
              {session ? (
                <Button
                  variant={expanded ? "secondary" : "outline"}
                  size="sm"
                  type="button"
                  onClick={() => onToggleAudio(session.id)}
                >
                  <AudioLinesIcon className="size-3.5" />
                  {de ? "Audio & Labor" : "Audio & Lab"}
                </Button>
              ) : null}
              {turn ? (
                <>
                  {onFormatReply && (turn.decision === "execute" || Boolean(turn.speech)) ? (
                    <Button variant="outline" size="sm" type="button" onClick={() => onFormatReply(turn)}>
                      <PenLineIcon data-icon="inline-start" className="size-3.5" />
                      {t.customizeReply}
                    </Button>
                  ) : null}
                  <Button variant="ghost" size="sm" type="button" onClick={() => onOpenWhy(turn)}>
                    {whyThisBand(t)}
                  </Button>
                  <Button variant="ghost" size="sm" type="button" onClick={() => onReplay(heard)} disabled={!canJournalReplay(turn)}>
                    {t.replay}
                  </Button>
                </>
              ) : heard ? (
                <Button variant="ghost" size="sm" type="button" onClick={() => onReplay(heard)}>
                  {t.replay}
                </Button>
              ) : null}
              {heard ? (
                <Button
                  variant="ghost"
                  size="sm"
                  type="button"
                  onClick={() => askLotse(`"${heard}" → ${dec}${turn?.speech ? ` (${turn.speech})` : ""}`)}
                >
                  <SparklesIcon data-icon="inline-start" className="size-3.5" />
                  {lCopy.askLotse}
                </Button>
              ) : null}
            </div>
          </div>

          {heard ? <p className="heard-quote break-words m-0">{heard}</p> : <p className="muted m-0">—</p>}

          {session && !expanded && miniBars.length > 0 ? (
            <button
              type="button"
              onClick={() => onToggleAudio(session.id)}
              className="klar-mini-wave cursor-pointer text-left hover:opacity-100 transition"
              aria-label={de ? "Audio-Wellenform öffnen" : "Open audio waveform"}
            >
              {miniBars.map((v, i) => (
                <span key={i} style={{ height: `${Math.max(18, Math.round(v * 100))}%`, background: spkColor || "var(--primary)" }} />
              ))}
            </button>
          ) : null}

          {toolCalls.length > 0 ? (
            <div className="klar-tool-guard-strip" aria-label={de ? "Klar-geschützte Tool-Aufrufe" : "Klar-guarded tool calls"}>
              {toolCalls.map((tc, idx) => {
                const verdictClass =
                  tc.verdict === "allow"
                    ? "is-allow"
                    : tc.verdict === "confirm"
                      ? "is-confirm"
                      : "is-deny";
                const VerdictIcon =
                  tc.verdict === "allow"
                    ? ShieldCheckIcon
                    : tc.verdict === "confirm"
                      ? ShieldAlertIcon
                      : ShieldBanIcon;
                const verdictLabel =
                  tc.verdict === "allow"
                    ? de
                      ? "Klar erlaubt"
                      : "Klar allowed"
                    : tc.verdict === "confirm"
                      ? de
                        ? "Bestätigung"
                        : "Confirm"
                      : de
                        ? "Blockiert"
                        : "Blocked";
                return (
                  <span
                    key={`${tc.name}-${idx}`}
                    className={`klar-tool-guard-pill ${verdictClass}`}
                    title={tc.reason || verdictLabel}
                  >
                    <VerdictIcon className="size-3 shrink-0" aria-hidden="true" />
                    <span className="font-medium">{tc.name}</span>
                    {tc.target ? <span className="opacity-75 truncate max-w-[140px]">· {tc.target}</span> : null}
                    <span className="klar-tool-guard-verdict">{verdictLabel}</span>
                    {tc.latency_ms != null ? <span className="mono opacity-70">{tc.latency_ms}ms</span> : null}
                  </span>
                );
              })}
            </div>
          ) : null}

          {turn?.speech ? (
            <div className="speech-box" style={{ borderInlineStartColor: accent }}>
              <p className="muted m-0 flex flex-wrap items-center gap-1.5">
                {turn.speech_source === "chat" ? <span className="chip">{t.speechChat}</span> : null}
                {turn.speech_source === "refine" ? <span className="chip">{t.speechRefined}</span> : null}
                {refineBand ? <span className="chip">{refineBandLabel(refineBand, t)}</span> : null}
                <span className="min-w-0 break-words">{turn.speech}</span>
              </p>
            </div>
          ) : null}

          <TurnLatencyWaterfall turn={turn} session={session} locale={locale} compact />

          {session && expanded ? (
            <Suspense fallback={null}>
              <VoiceSessionInspector
                session={session}
                people={voicePeople}
                settings={voiceSettings}
                locale={locale}
                onChanged={onVoiceChanged}
              />
            </Suspense>
          ) : null}

          {turn ? (
            <div className="flow pt-0.5">
              <MarkWrong turn={turn} t={t} />
              {canTeachFromMiss(turn) && (
                <TeachFromMiss
                  heard={heard}
                  t={t}
                  onReplay={onReplay}
                  onTeach={onTeach}
                  intent={teachIntentFromNames(turn.last_names ?? [])}
                />
              )}
            </div>
          ) : null}
        </CardContent>
      </Card>
    </div>
  );
}
