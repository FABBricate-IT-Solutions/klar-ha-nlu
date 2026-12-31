import { AudioLinesIcon, MessageSquareIcon, SearchIcon, SparklesIcon, WavesIcon } from "lucide-react";
import { lazy, Suspense, useCallback, useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { api, type RetentionDeleteParams } from "../api";
import { Empty } from "../components/common";
import { ConversationTimelineRow } from "../components/ConversationTimelineRow";
import { RetentionCleanupButton } from "../components/RetentionCleanupButton";
import { lotseCopy } from "../components/lotse/lotseCopy";
import { clearLotsePageSnapshot, publishLotsePageSnapshot } from "../components/lotse/lotsePageSnapshot";
import { askLotse } from "../components/lotse/lotseAsk";
import { WhyDrawer, journalHeard } from "../components/WhyDrawer";

const ReplyFormatDrawer = lazy(async () => {
  const mod = await import("../components/reply-studio/ReplyFormatDrawer");
  return { default: mod.ReplyFormatDrawer };
});
import {
  voiceApi,
  type PersonSummary,
  type SessionRecord,
  type VoiceSettings,
} from "../components/voice/voiceApi";
import { fill, type Messages } from "../i18n";
import { mergeTurnsAndVoiceSessions, type UnifiedTimelineItem } from "../lib/correlateTimeline";
import { turnMatchesQuery } from "../lib/journalLive";
import type { ConversationTurn } from "../types";

const DECISIONS = ["", "execute", "confirm", "clarify", "reject", "chat", "chat_data_external", "error"] as const;
type DecisionFilter = (typeof DECISIONS)[number];

function dayBucketKey(tsMs: number): string {
  if (!Number.isFinite(tsMs) || tsMs <= 0) return "unknown";
  const d = new Date(tsMs);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function dayBucketLabel(key: string, tsMs: number, locale: string): string {
  const de = locale.toLowerCase().startsWith("de");
  const now = new Date();
  if (key === dayBucketKey(now.getTime())) return de ? "Heute" : "Today";
  if (key === dayBucketKey(now.getTime() - 86_400_000)) return de ? "Gestern" : "Yesterday";
  if (!Number.isFinite(tsMs) || tsMs <= 0) return "—";
  return new Date(tsMs).toLocaleDateString(de ? "de-DE" : undefined, { day: "numeric", month: "short", year: "numeric" });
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

function unifiedMatches(item: UnifiedTimelineItem, query: string, decision: DecisionFilter, audioOnly: boolean): boolean {
  if (audioOnly && !item.session) return false;
  if (item.turn) {
    if (turnMatchesQuery(item.turn, query, decision)) return true;
    if (!decision && item.session && query.trim()) {
      const q = query.trim().toLowerCase();
      return (
        item.session.transcript.toLowerCase().includes(q) ||
        item.session.satellite_name.toLowerCase().includes(q) ||
        (item.session.summary.speaker?.name || "").toLowerCase().includes(q)
      );
    }
    return false;
  }
  if (!item.session) return false;
  const sessDecision = item.session.summary.rejected ? "reject" : "chat";
  if (decision && decision !== sessDecision) return false;
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return (
    item.session.transcript.toLowerCase().includes(q) ||
    item.session.satellite_name.toLowerCase().includes(q) ||
    (item.session.summary.speaker?.name || "").toLowerCase().includes(q)
  );
}

export function ConversationsPage({
  t,
  locale,
  turns,
  live,
  focusSessionId,
  onReplay,
  onTeach,
  onRefresh,
}: {
  t: Messages;
  locale: string;
  turns: ConversationTurn[] | null;
  live?: boolean;
  focusSessionId?: string | null;
  onReplay: (text: string) => void;
  onTeach?: (heard: string) => void;
  onRefresh?: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [why, setWhy] = useState<ConversationTurn | null>(null);
  const [formatTurn, setFormatTurn] = useState<ConversationTurn | null>(null);
  const [query, setQuery] = useState("");
  const [decision, setDecision] = useState<DecisionFilter>("");
  const [audioOnly, setAudioOnly] = useState(false);
  const [voiceSessions, setVoiceSessions] = useState<SessionRecord[]>([]);
  const [voicePeople, setVoicePeople] = useState<PersonSummary[]>([]);
  const [voiceSettings, setVoiceSettings] = useState<VoiceSettings | undefined>(undefined);
  const [expandedSessionId, setExpandedSessionId] = useState<string | null>(focusSessionId ?? null);
  const lCopy = lotseCopy(locale);

  const loadVoice = useCallback(() => {
    void Promise.all([
      voiceApi.sessions(200).catch(() => [] as SessionRecord[]),
      voiceApi.people().catch(() => [] as PersonSummary[]),
      voiceApi.status().catch(() => null),
    ]).then(([sess, ppl, st]) => {
      setVoiceSessions(sess);
      setVoicePeople(ppl);
      if (st?.settings) setVoiceSettings(st.settings);
    });
  }, []);

  useEffect(() => {
    loadVoice();
  }, [loadVoice, turns?.length]);

  // Live Klar Voice SSE: attach newly saved audio recordings immediately when spawn_blocking finishes.
  useEffect(() => {
    const ctrl = new AbortController();
    let timer: number | null = null;
    const connect = () => {
      if (ctrl.signal.aborted) return;
      voiceApi
        .subscribeLive((ev) => {
          if (ev.event === "session_created" && ev.data && typeof ev.data.id === "string") {
            const rec = ev.data as unknown as SessionRecord;
            setVoiceSessions((prev) => [rec, ...prev.filter((s) => s.id !== rec.id)].slice(0, 200));
          } else if (ev.event === "sessions_cleared") {
            loadVoice();
          }
        }, ctrl.signal)
        .catch(() => {
          if (!ctrl.signal.aborted) timer = window.setTimeout(connect, 5000);
        });
    };
    connect();
    return () => {
      if (timer !== null) window.clearTimeout(timer);
      ctrl.abort();
    };
  }, [loadVoice]);

  const activeExpandedId = expandedSessionId ?? focusSessionId ?? null;
  const unified = useMemo(() => mergeTurnsAndVoiceSessions(turns || [], voiceSessions), [turns, voiceSessions]);
  const audioCount = useMemo(() => unified.filter((u) => Boolean(u.session)).length, [unified]);
  const items = useMemo(() => unified.filter((item) => unifiedMatches(item, query, decision, audioOnly)), [unified, query, decision, audioOnly]);

  const journalStats = useMemo(() => {
    const counts = { execute: 0, confirm: 0, clarify: 0, reject: 0, chat: 0 };
    const speakers = new Map<string, { name: string; color: string; count: number }>();
    for (const item of unified) {
      const dec = item.turn?.decision ?? (item.session?.summary.rejected ? "reject" : "chat");
      if (dec === "execute") counts.execute += 1;
      else if (dec === "confirm") counts.confirm += 1;
      else if (dec === "clarify") counts.clarify += 1;
      else if (dec === "reject" || dec === "error") counts.reject += 1;
      else counts.chat += 1;
      const spkName = item.turn?.speaker_name || item.session?.summary.speaker?.name || "";
      const spkColor = item.turn?.speaker_color || item.session?.summary.speaker?.color || "var(--primary)";
      if (spkName) {
        const key = spkName.toLowerCase();
        const prev = speakers.get(key);
        if (prev) prev.count += 1;
        else speakers.set(key, { name: spkName, color: spkColor, count: 1 });
      }
    }
    const total = unified.length;
    const localPct = total > 0 ? Math.round(((counts.execute + counts.confirm) / total) * 100) : 0;
    return { total, localPct, counts, speakers: [...speakers.values()].sort((a, b) => b.count - a.count).slice(0, 5) };
  }, [unified]);

  useEffect(() => {
    publishLotsePageSnapshot({
      tab: "conversations",
      search: query.trim() || undefined,
      domain: decision || "all",
      visible_entities: items.slice(0, 8).map((item) => {
        const when = item.ts_ms ? new Date(item.ts_ms).toLocaleTimeString(locale) : "";
        const text = item.turn ? journalHeard(item.turn) || item.turn.speech || "—" : item.session?.transcript || "—";
        const dec = item.turn?.decision || (item.session?.summary.rejected ? "reject" : "voice");
        return `${when} [${dec}] ${text}`.slice(0, 120);
      }),
      visible_total: items.length,
    });
    return () => clearLotsePageSnapshot("conversations");
  }, [items, query, decision, locale]);

  const groupedItems = useMemo(() => {
    const groups: { key: string; label: string; rows: UnifiedTimelineItem[] }[] = [];
    for (const item of items) {
      const key = dayBucketKey(item.ts_ms);
      const lastGroup = groups.at(-1);
      if (lastGroup && lastGroup.key === key) lastGroup.rows.push(item);
      else groups.push({ key, label: dayBucketLabel(key, item.ts_ms, locale), rows: [item] });
    }
    return groups;
  }, [items, locale]);

  const deleteAllUnified = async (params: RetentionDeleteParams) => {
    const [convRes, voiceRes] = await Promise.all([
      api.deleteConversations(params),
      voiceSessions.length > 0
        ? voiceApi.deleteSessions(params).catch(() => ({ deleted: 0, remaining: voiceSessions.length }))
        : Promise.resolve({ deleted: 0, remaining: 0 }),
    ]);
    return { deleted: convRes.deleted + voiceRes.deleted, remaining: convRes.remaining + voiceRes.remaining };
  };

  return (
    <div className="page">
      <section className="klar-settings-hero mb-5">
        <div className="flex flex-col gap-1.5 max-w-2xl min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <MessageSquareIcon className="size-4" />
            </span>
            <h1 className="m-0">{t.conversations}</h1>
            {live ? (
              <span className="pill hot">
                <span className="live-dot" aria-hidden="true" />
                {t.journalLive}
              </span>
            ) : null}
          </div>
          <p className="muted m-0 text-sm">{t.journalHint}</p>
        </div>
        {unified.length > 0 ? (
          <div className="flex flex-wrap items-center gap-2">
            <RetentionCleanupButton
              locale={locale}
              kind="conversations"
              timestampsMs={unified.map((u) => u.ts_ms).filter((ms) => ms > 0)}
              onDelete={deleteAllUnified}
              onDeleted={() => {
                onRefresh?.();
                loadVoice();
              }}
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
                  {journalStats.localPct}% {de ? "lokal" : "local"}
                </span>
                {audioCount > 0 ? (
                  <span className="chip mono inline-flex items-center gap-1.5">
                    <WavesIcon className="size-3 text-primary" aria-hidden="true" />
                    {audioCount} Audio
                  </span>
                ) : null}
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
              {audioCount > 0 ? (
                <button
                  type="button"
                  className={`chip inline-flex items-center gap-1.5${audioOnly ? " on" : ""}`}
                  onClick={() => setAudioOnly((v) => !v)}
                >
                  <AudioLinesIcon className="size-3" aria-hidden="true" />
                  {de ? "Mit Audio" : "With audio"} ({audioCount})
                </button>
              ) : null}
            </div>
            {turns ? (
              <p className="caption tabular m-0">
                {fill(t.journalFilterCount, { shown: String(items.length), total: String(unified.length) })}
              </p>
            ) : null}
          </div>
        </CardContent>
      </Card>

      {turns === null && voiceSessions.length === 0 && <div className="card">{t.loading}</div>}
      {turns !== null && items.length === 0 && (
        <Empty
          text={unified.length === 0 ? t.noConversations : t.journalFilterEmpty}
          action={unified.length === 0 ? <p className="caption">{t.conversationsEmptyHint}</p> : null}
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
              {group.rows.map((item) => (
                <ConversationTimelineRow
                  key={item.key}
                  item={item}
                  t={t}
                  locale={locale}
                  expanded={Boolean(item.session && activeExpandedId === item.session.id)}
                  voicePeople={voicePeople}
                  voiceSettings={voiceSettings}
                  onToggleAudio={(sid) => setExpandedSessionId(activeExpandedId === sid ? null : sid)}
                  onOpenWhy={setWhy}
                  onFormatReply={setFormatTurn}
                  onReplay={onReplay}
                  onTeach={onTeach}
                  onVoiceChanged={loadVoice}
                />
              ))}
            </div>
          </div>
        ))}
      </div>
      {why && <WhyDrawer turn={why} t={t} onClose={() => setWhy(null)} />}
      {formatTurn && (
        <Suspense fallback={null}>
          <ReplyFormatDrawer
            turn={formatTurn}
            t={t}
            locale={locale}
            onClose={() => setFormatTurn(null)}
            onSaved={onRefresh}
          />
        </Suspense>
      )}
    </div>
  );
}
