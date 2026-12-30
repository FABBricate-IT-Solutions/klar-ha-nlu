import { SearchIcon, SparklesIcon } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { api } from "../api";
import { Empty } from "../components/common";
import { DecisionBadge } from "../components/DecisionBadge";
import { RetentionCleanupButton } from "../components/RetentionCleanupButton";
import { lotseCopy } from "../components/lotse/lotseCopy";
import { clearLotsePageSnapshot, publishLotsePageSnapshot } from "../components/lotse/lotsePageSnapshot";
import { MarkWrong } from "../components/MarkWrong";
import { canTeachFromMiss, TeachFromMiss, teachIntentFromNames } from "../components/TeachFromMiss";
import { askLotse } from "../components/lotse/lotseAsk";
import { WhyDrawer, canJournalReplay, journalHeard, whyThisBand } from "../components/WhyDrawer";
import { fill, type Messages } from "../i18n";
import { turnMatchesQuery } from "../lib/journalLive";
import type { ConversationTurn, RefineBand } from "../types";
import { refineBandLabel } from "./ParsePage";

const DECISIONS = ["", "execute", "confirm", "clarify", "reject", "chat", "chat_data_external", "error"] as const;

type DecisionFilter = (typeof DECISIONS)[number];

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

function turnWhen(turn: ConversationTurn, locale: string | undefined): string {
  return turn.ts_ms ? new Date(turn.ts_ms).toLocaleTimeString(locale) : "";
}

function dayBucketKey(tsMs: number): string {
  if (!Number.isFinite(tsMs) || tsMs <= 0) return "unknown";
  const d = new Date(tsMs);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function dayBucketLabel(key: string, tsMs: number, locale: string): string {
  const de = locale.toLowerCase().startsWith("de");
  const now = new Date();
  const todayKey = dayBucketKey(now.getTime());
  const yestKey = dayBucketKey(now.getTime() - 86_400_000);
  if (key === todayKey) return de ? "Heute" : "Today";
  if (key === yestKey) return de ? "Gestern" : "Yesterday";
  if (!Number.isFinite(tsMs) || tsMs <= 0) return "—";
  return new Date(tsMs).toLocaleDateString(de ? "de-DE" : undefined, { day: "numeric", month: "short", year: "numeric" });
}

function decisionNodeColor(decision: string): string {
  if (decision === "execute") return "var(--high)";
  if (decision === "confirm") return "var(--brand)";
  if (decision === "clarify") return "var(--medium)";
  if (decision === "reject" || decision === "error") return "var(--danger)";
  return "var(--cyan)";
}

function decisionLabel(t: Messages, decision: DecisionFilter): string {
  switch (decision) {
    case "":
      return t.journalFilterAll;
    case "execute":
      return t.labDecisionExecute;
    case "confirm":
      return "confirm";
    case "clarify":
      return "clarify";
    case "reject":
      return "reject";
    case "chat":
      return t.llmKindChat;
    case "chat_data_external":
      return "chat_data_external";
    case "error":
      return "error";
    default: {
      const _never: never = decision;
      return _never;
    }
  }
}

function asDecisionFilter(raw: string): DecisionFilter {
  for (const value of DECISIONS) {
    if (value === raw) return value;
  }
  return "";
}

export function ConversationsPage({
  t,
  locale,
  turns,
  live,
  onReplay,
  onTeach,
  onRefresh,
}: {
  t: Messages;
  locale: string;
  /** Live journal from App (SSE). Null while the first load is in flight. */
  turns: ConversationTurn[] | null;
  live?: boolean;
  onReplay: (text: string) => void;
  onTeach?: (heard: string) => void;
  onRefresh?: () => void;
}) {
  const [why, setWhy] = useState<ConversationTurn | null>(null);
  const [query, setQuery] = useState("");
  const [decision, setDecision] = useState<DecisionFilter>("");
  const lCopy = lotseCopy(locale);

  const items = useMemo(() => {
    const sorted = [...(turns || [])].sort((a, b) => (b.ts_ms || 0) - (a.ts_ms || 0));
    return sorted.filter((turn) => turnMatchesQuery(turn, query, decision));
  }, [turns, query, decision]);

  const journalStats = useMemo(() => {
    const all = turns || [];
    const counts = { execute: 0, confirm: 0, clarify: 0, reject: 0, chat: 0 };
    const speakers = new Map<string, { name: string; color: string; count: number }>();
    for (const row of all) {
      if (row.decision === "execute") counts.execute += 1;
      else if (row.decision === "confirm") counts.confirm += 1;
      else if (row.decision === "clarify") counts.clarify += 1;
      else if (row.decision === "reject" || row.decision === "error") counts.reject += 1;
      else counts.chat += 1;
      if (row.speaker_name) {
        const key = row.speaker_name.toLowerCase();
        const prev = speakers.get(key);
        if (prev) prev.count += 1;
        else speakers.set(key, { name: row.speaker_name, color: row.speaker_color || "var(--primary)", count: 1 });
      }
    }
    const total = all.length;
    const localPct = total > 0 ? Math.round(((counts.execute + counts.confirm) / total) * 100) : 0;
    return {
      total,
      localPct,
      counts,
      speakers: [...speakers.values()].sort((a, b) => b.count - a.count).slice(0, 5),
    };
  }, [turns]);

  useEffect(() => {
    publishLotsePageSnapshot({
      tab: "conversations",
      search: query.trim() || undefined,
      domain: decision || "all",
      visible_entities: items.slice(0, 8).map((turn) => {
        const when = turnWhen(turn, locale);
        const heard = journalHeard(turn);
        return `${when} [${turn.decision}] ${heard || turn.speech || "—"}`.slice(0, 120);
      }),
      visible_total: items.length,
    });
    return () => clearLotsePageSnapshot("conversations");
  }, [items, query, decision, locale]);

  const groupedItems = useMemo(() => {
    const groups: { key: string; label: string; rows: ConversationTurn[] }[] = [];
    for (const turn of items) {
      const key = dayBucketKey(turn.ts_ms || 0);
      const lastGroup = groups.at(-1);
      if (lastGroup && lastGroup.key === key) {
        lastGroup.rows.push(turn);
      } else {
        groups.push({ key, label: dayBucketLabel(key, turn.ts_ms || 0, locale), rows: [turn] });
      }
    }
    return groups;
  }, [items, locale]);

  return (
    <div className="page">
      <section className="hero">
        <div className="flex flex-col gap-1.5 max-w-2xl">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1>{t.conversations}</h1>
            {live ? (
              <span className="pill hot">
                <span className="live-dot" aria-hidden="true" />
                {t.journalLive}
              </span>
            ) : null}
          </div>
          <p className="muted m-0">{t.journalHint}</p>
        </div>
        {turns && turns.length > 0 ? (
          <div className="flex flex-wrap items-center gap-2">
            <RetentionCleanupButton
              locale={locale}
              kind="conversations"
              timestampsMs={turns.map((turn) => turn.ts_ms || 0).filter((ms) => ms > 0)}
              onDelete={(params) => api.deleteConversations(params)}
              onDeleted={() => onRefresh?.()}
            />
            <Button variant="outline" size="sm" type="button" onClick={() => askLotse(lCopy.promptRecentMisses)}>
              <SparklesIcon data-icon="inline-start" className="size-3.5" />
              {lCopy.askLotse}
            </Button>
          </div>
        ) : null}
      </section>

      {journalStats.total > 0 ? (
        <Card className="mb-4 klar-surface-card klar-journal-ribbon">
          <CardContent className="flex flex-col gap-3 py-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="flex flex-wrap items-center gap-2">
                <span className="mono font-semibold text-foreground text-sm">{journalStats.total}</span>
                <span className="text-muted-foreground">{t.unitsTurns}</span>
                <span className="chip mono">
                  <span className="size-1.5 rounded-full" style={{ background: "var(--high)" }} />
                  {journalStats.localPct}% {locale.startsWith("de") ? "lokal" : "local"}
                </span>
              </div>
              {journalStats.speakers.length > 0 ? (
                <div className="flex flex-wrap items-center gap-1.5">
                  {journalStats.speakers.map((spk) => (
                    <span key={spk.name} className="chip inline-flex items-center gap-1.5 text-[11px]">
                      <span className="size-2 rounded-full" style={{ background: spk.color }} />
                      <span>{spk.name}</span>
                      <span className="mono text-muted-foreground">{spk.count}</span>
                    </span>
                  ))}
                </div>
              ) : null}
            </div>
            <div className="klar-ribbon-bar" role="group" aria-label={t.decisionMix}>
              {(
                [
                  ["execute", journalStats.counts.execute, "var(--high)"],
                  ["confirm", journalStats.counts.confirm, "var(--brand)"],
                  ["clarify", journalStats.counts.clarify, "var(--medium)"],
                  ["reject", journalStats.counts.reject, "var(--danger)"],
                  ["chat", journalStats.counts.chat, "var(--cyan)"],
                ] as const
              )
                .filter(([, count]) => count > 0)
                .map(([key, count, color]) => {
                  const pct = Math.max(3, Math.round((count / journalStats.total) * 100));
                  const selected = decision === key;
                  return (
                    <button
                      key={key}
                      type="button"
                      title={`${key}: ${count} (${pct}%)`}
                      aria-label={`${key}: ${count}`}
                      className={`klar-ribbon-seg ${selected ? "is-selected" : ""}`}
                      style={{ width: `${pct}%`, background: color }}
                      onClick={() => setDecision(selected ? "" : key)}
                    />
                  );
                })}
            </div>
          </CardContent>
        </Card>
      ) : null}

      <Card className="mb-4">
        <CardContent className="grid min-w-0 gap-3">
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
            <div className="relative min-w-0 flex-1">
              <SearchIcon className="size-4 text-muted-foreground absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
              <input
                value={query}
                className="input-with-icon"
                onChange={(ev) => setQuery(ev.target.value)}
                placeholder={t.journalSearch}
                aria-label={t.journalSearch}
              />
            </div>
            <select
              className="w-full sm:w-56 shrink-0"
              value={decision}
              onChange={(ev) => setDecision(asDecisionFilter(ev.target.value))}
              aria-label={t.journalFilterDecision}
            >
              {DECISIONS.map((value) => (
                <option key={value || "all"} value={value}>
                  {decisionLabel(t, value)}
                </option>
              ))}
            </select>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1.5">
              {DECISIONS.map((value) => (
                <button
                  key={value || "all"}
                  type="button"
                  className={`chip${decision === value ? " on" : ""}`}
                  onClick={() => setDecision(value)}
                >
                  {decisionLabel(t, value)}
                </button>
              ))}
            </div>
            {turns ? (
              <p className="caption tabular m-0">
                {fill(t.journalFilterCount, { shown: String(items.length), total: String(turns.length) })}
              </p>
            ) : null}
          </div>
        </CardContent>
      </Card>

      {turns === null && <div className="card">{t.loading}</div>}
      {turns && items.length === 0 && (
        <Empty
          text={turns.length === 0 ? t.noConversations : t.journalFilterEmpty}
          action={
            turns.length === 0 ? (
              <p className="caption">{t.conversationsEmptyHint}</p>
            ) : null
          }
        />
      )}

      <div className="klar-timeline">
        {groupedItems.map((group) => (
          <div key={group.key} className="klar-timeline-group">
            <div className="klar-timeline-day">
              <span className="klar-timeline-day-pill">
                <span>{group.label}</span>
                <span className="mono text-muted-foreground">{group.rows.length}</span>
              </span>
            </div>
            <div className="flex flex-col gap-3">
              {group.rows.map((turn, index) => {
                const heard = journalHeard(turn);
                const refineBand = turnRefineBand(turn.refine_band);
                const when = turnWhen(turn, locale);
                const accent = decisionNodeColor(turn.decision);
                return (
                  <div key={`${turn.conversation_id}-${turn.ts_ms}-${index}`} className="klar-timeline-item">
                    <span
                      className="klar-timeline-node"
                      style={{ background: accent, boxShadow: `0 0 0 4px color-mix(in srgb, ${accent} 18%, transparent)` }}
                      aria-hidden="true"
                    />
                    <Card className="klar-surface-card klar-timeline-card flex-1 min-w-0">
                      <CardContent className="grid min-w-0 gap-2.5 py-3.5">
                        <div className="conv-head">
                          <div className="flex flex-wrap items-center gap-2">
                            <h2 className="mono text-xs font-medium text-muted-foreground tabular m-0">{when || turn.decision}</h2>
                            <DecisionBadge decision={turn.decision} />
                            {turn.speaker_name ? (
                              <span className="chip inline-flex items-center gap-1.5">
                                <span
                                  className="size-2 rounded-full"
                                  style={{ background: turn.speaker_color || "var(--primary)" }}
                                />
                                {turn.speaker_name}
                                {turn.speaker_score != null ? ` ${Math.round(turn.speaker_score * 100)}%` : ""}
                              </span>
                            ) : null}
                            {turn.preferred_area ? <span className="chip">{t.heardIn}: {turn.preferred_area}</span> : null}
                          </div>
                          <div className="flex flex-wrap gap-1">
                            <Button variant="ghost" size="sm" type="button" onClick={() => setWhy(turn)}>
                              {whyThisBand(t)}
                            </Button>
                            <Button
                              variant="ghost"
                              size="sm"
                              type="button"
                              onClick={() => onReplay(heard)}
                              disabled={!canJournalReplay(turn)}
                            >
                              {t.replay}
                            </Button>
                            {heard ? (
                              <Button
                                variant="ghost"
                                size="sm"
                                type="button"
                                onClick={() => askLotse(`"${heard}" → ${turn.decision}${turn.speech ? ` (${turn.speech})` : ""}`)}
                              >
                                <SparklesIcon data-icon="inline-start" className="size-3.5" />
                                {lCopy.askLotse}
                              </Button>
                            ) : null}
                          </div>
                        </div>
                        {heard ? <p className="heard-quote break-words m-0">{heard}</p> : <p className="muted m-0">—</p>}
                        {turn.speech ? (
                          <div className="speech-box" style={{ borderInlineStartColor: accent }}>
                            <p className="muted m-0 flex flex-wrap items-center gap-1.5">
                              {turn.speech_source === "chat" ? <span className="chip">{t.speechChat}</span> : null}
                              {turn.speech_source === "refine" ? <span className="chip">{t.speechRefined}</span> : null}
                              {refineBand ? <span className="chip">{refineBandLabel(refineBand, t)}</span> : null}
                              <span className="min-w-0 break-words">{turn.speech}</span>
                            </p>
                          </div>
                        ) : null}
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
                      </CardContent>
                    </Card>
                  </div>
                );
              })}
            </div>
          </div>
        ))}
      </div>
      {why && <WhyDrawer turn={why} t={t} onClose={() => setWhy(null)} />}
    </div>
  );
}
