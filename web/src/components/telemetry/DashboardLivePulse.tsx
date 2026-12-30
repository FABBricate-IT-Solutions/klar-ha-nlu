import { ArrowRightIcon, ClockIcon, MessageSquareIcon, RadioIcon, RotateCcwIcon, SparklesIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Empty } from "../common";
import { DecisionBadge } from "../DecisionBadge";
import { askLotse } from "../lotse/lotseAsk";
import { lotseCopy } from "../lotse/lotseCopy";
import type { SessionRecord } from "../voice/voiceApi";
import { canJournalReplay, journalHeard, whyThisBand } from "../WhyDrawer";
import { TurnLatencyWaterfall } from "./TurnLatencyWaterfall";
import type { Messages } from "../../i18n";
import type { ConversationTurn, Locale } from "../../types";

function formatShortTime(tsMs: number, locale: string): string {
  if (!Number.isFinite(tsMs) || tsMs <= 0) return "";
  try {
    return new Date(tsMs).toLocaleTimeString(locale.startsWith("de") ? "de-DE" : undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return "";
  }
}

export function DashboardLivePulse({
  last,
  lastSession,
  turns,
  t,
  locale,
  live,
  busy,
  canTeach,
  undoSpeech,
  onOpenWhy,
  onReplay,
  onUndoLast,
  onTeach,
  onOpenConversations,
}: {
  last: ConversationTurn | null;
  lastSession?: SessionRecord | null;
  turns: ConversationTurn[];
  t: Messages;
  locale: Locale;
  live?: boolean;
  busy: boolean;
  canTeach: boolean;
  undoSpeech: string;
  onOpenWhy: () => void;
  onReplay: (text: string) => void;
  onUndoLast: () => void;
  onTeach?: (text: string) => void;
  onOpenConversations?: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const lCopy = lotseCopy(locale);
  const heard = last ? journalHeard(last) : "";
  const canReplay = last ? canJournalReplay(last) : false;
  const recent = turns.slice(-6).reverse();

  return (
    <Card className="klar-surface-card klar-live-pulse flex flex-1 flex-col">
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <MessageSquareIcon className="size-4 text-primary" aria-hidden="true" />
              <span>{last ? t.lastTurn : t.recent}</span>
            </CardTitle>
            {live ? (
              <span className="chip inline-flex items-center gap-1.5 text-[11px]">
                <span className="size-1.5 rounded-full bg-emerald-500 animate-pulse" aria-hidden="true" />
                Live
              </span>
            ) : null}
          </div>
          {onOpenConversations ? (
            <Button variant="ghost" size="sm" type="button" onClick={onOpenConversations}>
              {de ? "Alle Gespräche" : "All turns"}
              <ArrowRightIcon className="size-3.5" />
            </Button>
          ) : null}
        </div>
      </CardHeader>

      <CardContent className="flex flex-1 flex-col gap-4">
        {last ? (
          <div className="klar-pulse-spotlight">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-1.5">
                <DecisionBadge decision={last.decision} />
                {last.speaker_name ? (
                  <span className="chip inline-flex items-center gap-1.5">
                    <span
                      className="size-2 rounded-full"
                      style={{ background: last.speaker_color || "var(--primary)" }}
                    />
                    {last.speaker_name}
                  </span>
                ) : null}
                {last.preferred_area ? (
                  <span className="chip">
                    {t.heardIn}: {last.preferred_area}
                  </span>
                ) : null}
                {lastSession?.satellite_name ? (
                  <span className="chip inline-flex items-center gap-1">
                    <RadioIcon className="size-3 text-primary" aria-hidden="true" />
                    {lastSession.satellite_name}
                  </span>
                ) : null}
              </div>
              {last.ts_ms ? (
                <span className="mono inline-flex items-center gap-1 text-[11px] text-muted-foreground">
                  <ClockIcon className="size-3" aria-hidden="true" />
                  {formatShortTime(last.ts_ms, locale)}
                </span>
              ) : null}
            </div>

            {heard ? <p className="heard-quote mt-1">{heard}</p> : <p className="muted m-0">—</p>}
            {last.speech ? (
              <div className="speech-box">
                <p className="muted m-0 text-sm">{last.speech}</p>
              </div>
            ) : null}

            <TurnLatencyWaterfall turn={last} session={lastSession} locale={locale} />

            <div className="flex flex-wrap items-center gap-1.5 pt-1">
              <Button variant="ghost" size="sm" type="button" onClick={onOpenWhy}>
                {whyThisBand(t)}
              </Button>
              <Button variant="ghost" size="sm" type="button" onClick={() => onReplay(heard)} disabled={!canReplay}>
                {t.inLab}
              </Button>
              {heard ? (
                <Button
                  variant="ghost"
                  size="sm"
                  type="button"
                  onClick={() => askLotse(`"${heard}" → ${last.decision}${last.speech ? ` (${last.speech})` : ""}`)}
                >
                  <SparklesIcon data-icon="inline-start" className="size-3.5" />
                  {lCopy.askLotse}
                </Button>
              ) : null}
              {canTeach && heard ? (
                <Button variant="outline" size="sm" type="button" onClick={() => onTeach?.(heard)}>
                  {t.rememberAsPhrase}
                </Button>
              ) : null}
              <Button variant="outline" size="sm" type="button" onClick={onUndoLast} disabled={busy}>
                <RotateCcwIcon className="size-3.5" />
                {t.undoLastCommand}
              </Button>
            </div>

            {undoSpeech ? (
              <p className="muted m-0 text-xs" role="status">
                {undoSpeech}
              </p>
            ) : null}
          </div>
        ) : null}

        <div className="flex flex-col gap-2">
          <div className="flex items-center justify-between">
            <span className="klar-section-eyebrow">{t.recent}</span>
            {turns.length > 0 ? (
              <span className="mono text-[11px] text-muted-foreground">{turns.length}</span>
            ) : null}
          </div>
          {recent.length === 0 ? <Empty text={t.emptyBundle} /> : null}
          {recent.map((row) => {
            const line = journalHeard(row);
            return (
              <div className="recent-row klar-pulse-row" key={`${row.conversation_id}-${row.ts_ms}`}>
                <div className="flex items-center gap-2 min-w-0">
                  <DecisionBadge decision={row.decision} />
                  {row.speaker_name ? (
                    <span
                      className="size-2 rounded-full shrink-0"
                      title={row.speaker_name}
                      style={{ background: row.speaker_color || "var(--primary)" }}
                    />
                  ) : null}
                  <span className="truncate text-sm">{line || row.decision}</span>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  {row.ts_ms ? (
                    <span className="mono hidden sm:inline text-[11px] text-muted-foreground">
                      {formatShortTime(row.ts_ms, locale)}
                    </span>
                  ) : null}
                  <Button
                    variant="ghost"
                    size="sm"
                    type="button"
                    onClick={() => onReplay(line)}
                    disabled={!canJournalReplay(row)}
                  >
                    {t.replay}
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
}
