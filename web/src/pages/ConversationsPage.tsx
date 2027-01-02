import { AudioLinesIcon, ChevronDownIcon, MessageSquareIcon, SearchIcon, ShieldCheckIcon, SparklesIcon, WavesIcon } from "lucide-react";
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import "../components/conversations/conversations.css";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { api, type RetentionDeleteParams } from "../api";
import { Empty } from "../components/common";
import { ConversationTimelineRow } from "../components/ConversationTimelineRow";
import { CondensedTimelineRail, type CondensedDayGroup } from "../components/conversations/CondensedTimelineRail";
import { MobileTimelineBarAndSheet } from "../components/conversations/MobileTimelineSheet";
import { PersonKvSlotStrip, type SpeakerThreadSummary } from "../components/conversations/PersonKvSlotStrip";
import { RetentionCleanupButton } from "../components/RetentionCleanupButton";
import { lotseCopy } from "../components/lotse/lotseCopy";
import { clearLotsePageSnapshot, publishLotsePageSnapshot } from "../components/lotse/lotsePageSnapshot";
import { askLotse } from "../components/lotse/lotseAsk";
import { WhyDrawer, journalHeard } from "../components/WhyDrawer";
import {
  voiceApi,
  type PersonSummary,
  type SessionRecord,
  type VoiceSettings,
} from "../components/voice/voiceApi";
import { fill, type Messages } from "../i18n";
import { mergeTurnsAndVoiceSessions, type UnifiedTimelineItem } from "../lib/correlateTimeline";
import { turnMatchesQuery } from "../lib/journalLive";
import type { ConversationTurn, PersonContextSlotView } from "../types";

const ReplyFormatDrawer = lazy(async () => {
  const mod = await import("../components/reply-studio/ReplyFormatDrawer");
  return { default: mod.ReplyFormatDrawer };
});

const DECISIONS = ["", "execute", "confirm", "clarify", "reject", "chat", "chat_data_external", "error"] as const;
type DecisionFilter = (typeof DECISIONS)[number];

const PAGE_SIZE = 24;
const FOLLOWUP_WINDOW_MS = 5 * 60 * 1000;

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

function escapeAttr(val: string): string {
  if (typeof CSS !== "undefined" && typeof CSS.escape === "function") {
    return CSS.escape(val);
  }
  return val.replace(/["\\]/g, "\\$&");
}

function itemSpeakerKeys(item: UnifiedTimelineItem): string[] {
  const keys: string[] = [];
  const id = (item.turn?.speaker_id || item.session?.summary.speaker?.id || "").trim().toLowerCase();
  const name = (item.turn?.speaker_name || item.session?.summary.speaker?.name || "").trim().toLowerCase();
  if (id) keys.push(id);
  if (name && name !== id) keys.push(name);
  return keys;
}

function itemSpeakerKey(item: UnifiedTimelineItem): string {
  return itemSpeakerKeys(item)[0] || "";
}

function unifiedMatches(
  item: UnifiedTimelineItem,
  query: string,
  decision: DecisionFilter,
  audioOnly: boolean,
  speakerFilter: string,
): boolean {
  if (audioOnly && !item.session) return false;
  if (speakerFilter && !itemSpeakerKeys(item).includes(speakerFilter)) return false;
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
  const [selectedSpeaker, setSelectedSpeaker] = useState("");
  const [voiceSessions, setVoiceSessions] = useState<SessionRecord[]>([]);
  const [voicePeople, setVoicePeople] = useState<PersonSummary[]>([]);
  const [voiceSettings, setVoiceSettings] = useState<VoiceSettings | undefined>(undefined);
  const [kvSlots, setKvSlots] = useState<PersonContextSlotView[]>([]);
  const [resettingSlot, setResettingSlot] = useState<string | null>(null);
  const [expandedSessionId, setExpandedSessionId] = useState<string | null>(focusSessionId ?? null);
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const [activeKey, setActiveKey] = useState<string | null>(null);
  const [jumpHighlightKey, setJumpHighlightKey] = useState<string | null>(null);
  const [mobileSheetOpen, setMobileSheetOpen] = useState(false);

  const lCopy = lotseCopy(locale);
  const sentinelRef = useRef<HTMLDivElement | null>(null);
  const streamTopRef = useRef<HTMLDivElement | null>(null);
  const pendingJumpRef = useRef<string | null>(null);
  const highlightTimerRef = useRef<number | null>(null);

  const loadVoiceAndKv = useCallback(() => {
    void Promise.all([
      voiceApi.sessions(200).catch(() => [] as SessionRecord[]),
      voiceApi.people().catch(() => [] as PersonSummary[]),
      voiceApi.status().catch(() => null),
      api.kvSlots().catch(() => [] as PersonContextSlotView[]),
    ]).then(([sess, ppl, st, slots]) => {
      setVoiceSessions(sess);
      setVoicePeople(ppl);
      if (st?.settings) setVoiceSettings(st.settings);
      setKvSlots(slots);
    });
  }, []);

  const latestTurnSig = useMemo(() => {
    if (!turns || turns.length === 0) return "0";
    const last = turns[turns.length - 1];
    return `${turns.length}:${last?.ts_ms ?? 0}:${last?.speech?.length ?? 0}:${last?.kv_cached_tokens ?? 0}:${last?.tool_calls?.length ?? 0}`;
  }, [turns]);

  useEffect(() => {
    loadVoiceAndKv();
  }, [loadVoiceAndKv, turns?.length]);

  // Refresh live KV-slot counters immediately whenever the latest turn updates in-place via SSE.
  useEffect(() => {
    if (latestTurnSig === "0") return;
    void api.kvSlots().then(setKvSlots).catch(() => undefined);
  }, [latestTurnSig]);

  useEffect(() => {
    return () => {
      if (highlightTimerRef.current !== null) window.clearTimeout(highlightTimerRef.current);
    };
  }, []);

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
            loadVoiceAndKv();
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
  }, [loadVoiceAndKv]);

  const activeExpandedId = expandedSessionId ?? focusSessionId ?? null;
  const unified = useMemo(() => mergeTurnsAndVoiceSessions(turns || [], voiceSessions), [turns, voiceSessions]);
  const audioCount = useMemo(() => unified.filter((u) => Boolean(u.session)).length, [unified]);
  const guardedToolCount = useMemo(
    () => unified.reduce((sum, u) => sum + (u.turn?.tool_calls?.length ?? 0), 0),
    [unified],
  );
  const items = useMemo(
    () => unified.filter((item) => unifiedMatches(item, query, decision, audioOnly, selectedSpeaker)),
    [unified, query, decision, audioOnly, selectedSpeaker],
  );

  // Derived safe visible slice without setState-in-effect on filter changes.
  const effectiveVisible = Math.min(Math.max(PAGE_SIZE, visibleCount), items.length);
  const visibleItems = useMemo(() => items.slice(0, effectiveVisible), [items, effectiveVisible]);

  // Follow-up detection: items are newest-first, so index+1 is the previous turn in time.
  const followUpKeys = useMemo(() => {
    const set = new Set<string>();
    for (let i = 0; i < items.length - 1; i++) {
      const cur = items[i]!;
      const prev = items[i + 1]!;
      const curSpk = itemSpeakerKey(cur);
      const prevSpk = itemSpeakerKey(prev);
      if (curSpk && curSpk === prevSpk && cur.ts_ms > 0 && prev.ts_ms > 0 && cur.ts_ms - prev.ts_ms <= FOLLOWUP_WINDOW_MS) {
        set.add(cur.key);
      }
    }
    return set;
  }, [items]);

  // Merge journal speakers + live per-person KV slots for the PersonKvSlotStrip.
  const speakerThreads = useMemo<SpeakerThreadSummary[]>(() => {
    const map = new Map<string, SpeakerThreadSummary>();
    for (const item of unified) {
      const id = itemSpeakerKey(item);
      if (!id) continue;
      const name = item.turn?.speaker_name || item.session?.summary.speaker?.name || id;
      const color = item.turn?.speaker_color || item.session?.summary.speaker?.color || "var(--primary)";
      const prev = map.get(id);
      if (prev) prev.count += 1;
      else map.set(id, { id, name, color, count: 1 });
    }
    for (const slot of kvSlots) {
      const slotId = (slot.speaker_id || "").trim().toLowerCase();
      const slotLabel = (slot.label || "").trim().toLowerCase();
      const spkKey = slotId || slotLabel;
      if (!spkKey) continue;
      let existing = (slotId ? map.get(slotId) : undefined) ?? (slotLabel ? map.get(slotLabel) : undefined);
      if (!existing && slotLabel) {
        existing = [...map.values()].find((v) => v.name.trim().toLowerCase() === slotLabel);
      }
      if (existing) {
        existing.slot = slot;
        if (!existing.color && slot.color) existing.color = slot.color;
      } else {
        map.set(spkKey, {
          id: spkKey,
          name: slot.label,
          color: slot.color || "var(--primary)",
          count: slot.total_turns || slot.turn_count,
          slot,
        });
      }
    }
    return [...map.values()].sort((a, b) => {
      const aWarm = a.slot && a.slot.kv_cached_tokens > 0 ? 1 : 0;
      const bWarm = b.slot && b.slot.kv_cached_tokens > 0 ? 1 : 0;
      if (aWarm !== bWarm) return bWarm - aWarm;
      return b.count - a.count;
    });
  }, [unified, kvSlots]);

  const journalStats = useMemo(() => {
    const counts = { execute: 0, confirm: 0, clarify: 0, reject: 0, chat: 0 };
    for (const item of unified) {
      const dec = item.turn?.decision ?? (item.session?.summary.rejected ? "reject" : "chat");
      if (dec === "execute") counts.execute += 1;
      else if (dec === "confirm") counts.confirm += 1;
      else if (dec === "clarify") counts.clarify += 1;
      else if (dec === "reject" || dec === "error") counts.reject += 1;
      else counts.chat += 1;
    }
    const total = unified.length;
    const localPct = total > 0 ? Math.round(((counts.execute + counts.confirm) / total) * 100) : 0;
    return { total, localPct, counts };
  }, [unified]);

  // Full condensed timeline index across ALL matching items (so quick jumps work beyond infinite-scroll cutoff!).
  const condensedGroups = useMemo<CondensedDayGroup[]>(() => {
    const groups: CondensedDayGroup[] = [];
    for (let i = 0; i < items.length; i++) {
      const item = items[i]!;
      const key = dayBucketKey(item.ts_ms);
      const lastGroup = groups.at(-1);
      if (lastGroup && lastGroup.key === key) {
        lastGroup.rows.push({ item, globalIndex: i });
      } else {
        groups.push({
          key,
          label: dayBucketLabel(key, item.ts_ms, locale),
          firstIndex: i,
          rows: [{ item, globalIndex: i }],
        });
      }
    }
    return groups;
  }, [items, locale]);

  // Rendered day groups (limited to infinite-scroll window for instant rendering even with 1000+ turns!).
  const groupedVisible = useMemo(() => {
    const groups: { key: string; label: string; rows: UnifiedTimelineItem[] }[] = [];
    for (const item of visibleItems) {
      const key = dayBucketKey(item.ts_ms);
      const lastGroup = groups.at(-1);
      if (lastGroup && lastGroup.key === key) lastGroup.rows.push(item);
      else groups.push({ key, label: dayBucketLabel(key, item.ts_ms, locale), rows: [item] });
    }
    return groups;
  }, [visibleItems, locale]);

  const scrollToKey = useCallback((key: string) => {
    const el = document.querySelector<HTMLElement>(`[data-turn-key="${escapeAttr(key)}"]`);
    if (!el) return false;
    el.scrollIntoView({ behavior: "smooth", block: "center" });
    setActiveKey(key);
    setJumpHighlightKey(key);
    if (highlightTimerRef.current !== null) window.clearTimeout(highlightTimerRef.current);
    highlightTimerRef.current = window.setTimeout(() => {
      setJumpHighlightKey((cur) => (cur === key ? null : cur));
    }, 1500);
    return true;
  }, []);

  const handleJumpToItem = useCallback(
    (globalIndex: number, key: string) => {
      if (globalIndex >= effectiveVisible) {
        pendingJumpRef.current = key;
        setVisibleCount(Math.min(items.length, globalIndex + 12));
        return;
      }
      pendingJumpRef.current = null;
      scrollToKey(key);
    },
    [effectiveVisible, items.length, scrollToKey],
  );

  // Execute deferred scroll right after infinite-scroll expands for a quick-jump past the fold.
  useEffect(() => {
    const key = pendingJumpRef.current;
    if (!key) return;
    const raf = window.requestAnimationFrame(() => {
      if (scrollToKey(key)) {
        pendingJumpRef.current = null;
      }
    });
    return () => window.cancelAnimationFrame(raf);
  }, [effectiveVisible, scrollToKey]);

  const handleJumpTop = useCallback(() => {
    streamTopRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
    const first = items[0];
    if (first) setActiveKey(first.key);
  }, [items]);

  // Infinite scroll sentinel observer.
  useEffect(() => {
    const sentinel = sentinelRef.current;
    if (!sentinel || effectiveVisible >= items.length || typeof IntersectionObserver === "undefined") return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setVisibleCount((prev) => Math.min(items.length, prev + PAGE_SIZE));
        }
      },
      { rootMargin: "420px 0px" },
    );
    obs.observe(sentinel);
    return () => obs.disconnect();
  }, [effectiveVisible, items.length]);

  // Scroll-spy observer keeps the left condensed timeline synced with the viewport.
  useEffect(() => {
    if (visibleItems.length === 0 || typeof IntersectionObserver === "undefined") return;
    const nodes = Array.from(document.querySelectorAll<HTMLElement>("[data-turn-key]"));
    if (nodes.length === 0) return;
    const obs = new IntersectionObserver(
      (entries) => {
        let bestKey: string | null = null;
        let bestTop = Number.POSITIVE_INFINITY;
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          const top = Math.abs(entry.boundingClientRect.top - 110);
          if (top < bestTop) {
            bestTop = top;
            bestKey = entry.target.getAttribute("data-turn-key");
          }
        }
        if (bestKey) setActiveKey(bestKey);
      },
      { rootMargin: "-72px 0px -55% 0px", threshold: 0.05 },
    );
    for (const node of nodes) obs.observe(node);
    return () => obs.disconnect();
  }, [visibleItems]);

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

  const handleResetSlot = async (slotKey: string) => {
    setResettingSlot(slotKey);
    try {
      const next = await api.clearKvSlot(slotKey);
      setKvSlots(next);
      toast.success(de ? "Personen-Kontext & KV-Slot geleert" : "Person context & KV slot cleared");
    } catch {
      toast.error(de ? "KV-Slot konnte nicht geleert werden" : "Could not clear KV slot");
    } finally {
      setResettingSlot(null);
    }
  };

  const deleteAllUnified = async (params: RetentionDeleteParams) => {
    const [convRes, voiceRes] = await Promise.all([
      api.deleteConversations(params),
      voiceSessions.length > 0
        ? voiceApi.deleteSessions(params).catch(() => ({ deleted: 0, remaining: voiceSessions.length }))
        : Promise.resolve({ deleted: 0, remaining: 0 }),
    ]);
    return { deleted: convRes.deleted + voiceRes.deleted, remaining: convRes.remaining + voiceRes.remaining };
  };

  const remainingCount = Math.max(0, items.length - effectiveVisible);
  const resolvedActiveKey = activeKey ?? items[0]?.key ?? null;

  return (
    <div className="page">
      <div ref={streamTopRef} />
      <section className="klar-settings-hero mb-4">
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
                loadVoiceAndKv();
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
        <Card className="mb-4 klar-surface-card klar-journal-ribbon py-0">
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
                {guardedToolCount > 0 ? (
                  <span className="chip mono inline-flex items-center gap-1.5">
                    <ShieldCheckIcon className="size-3 text-emerald-400" aria-hidden="true" />
                    <span>{`${guardedToolCount} ${de ? "Tools (Klar Guard)" : "Tools (Klar Guard)"}`}</span>
                  </span>
                ) : null}
              </div>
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

            <PersonKvSlotStrip
              locale={locale}
              speakers={speakerThreads}
              selectedSpeaker={selectedSpeaker}
              onSelectSpeaker={(next) => {
                setSelectedSpeaker(next);
                setVisibleCount(PAGE_SIZE);
              }}
              onResetSlot={(slotKey) => void handleResetSlot(slotKey)}
              resettingSlot={resettingSlot}
            />
          </CardContent>
        </Card>
      ) : null}

      <Card className="mb-4 py-0">
        <CardContent className="grid min-w-0 gap-3 py-3.5">
          <div className="relative min-w-0">
            <SearchIcon className="size-4 text-muted-foreground absolute start-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              value={query}
              className="input-with-icon"
              onChange={(ev) => {
                setQuery(ev.target.value);
                setVisibleCount(PAGE_SIZE);
              }}
              placeholder={t.journalSearch}
              aria-label={t.journalSearch}
            />
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1.5">
              {DECISIONS.map((value) => (
                <button
                  key={value || "all"}
                  type="button"
                  className={`chip${decision === value ? " on" : ""}`}
                  onClick={() => {
                    setDecision(value);
                    setVisibleCount(PAGE_SIZE);
                  }}
                >
                  {decisionLabel(t, value)}
                </button>
              ))}
              {audioCount > 0 ? (
                <button
                  type="button"
                  className={`chip inline-flex items-center gap-1.5${audioOnly ? " on" : ""}`}
                  onClick={() => {
                    setAudioOnly((v) => !v);
                    setVisibleCount(PAGE_SIZE);
                  }}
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

      <MobileTimelineBarAndSheet
        groups={condensedGroups}
        totalCount={items.length}
        visibleCount={effectiveVisible}
        activeKey={resolvedActiveKey}
        open={mobileSheetOpen}
        onOpenChange={setMobileSheetOpen}
        locale={locale}
        onJumpToItem={handleJumpToItem}
        onJumpTop={handleJumpTop}
      />

      {turns === null && voiceSessions.length === 0 && <div className="card">{t.loading}</div>}
      {turns !== null && items.length === 0 && (
        <Empty
          text={unified.length === 0 ? t.noConversations : t.journalFilterEmpty}
          action={unified.length === 0 ? <p className="caption">{t.conversationsEmptyHint}</p> : null}
        />
      )}

      {items.length > 0 ? (
        <div className="klar-conv-layout">
          <div className="hidden lg:block min-w-0">
            <CondensedTimelineRail
              groups={condensedGroups}
              totalCount={items.length}
              visibleCount={effectiveVisible}
              activeKey={resolvedActiveKey}
              locale={locale}
              onJumpToItem={handleJumpToItem}
              onJumpTop={handleJumpTop}
            />
          </div>

          <div className="min-w-0 flex flex-col gap-4">
            <div className="klar-timeline">
              {groupedVisible.map((group) => (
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
                        highlighted={jumpHighlightKey === item.key}
                        isFollowUp={followUpKeys.has(item.key)}
                        voicePeople={voicePeople}
                        voiceSettings={voiceSettings}
                        onToggleAudio={(sid) => setExpandedSessionId(activeExpandedId === sid ? null : sid)}
                        onOpenWhy={setWhy}
                        onFormatReply={setFormatTurn}
                        onReplay={onReplay}
                        onTeach={onTeach}
                        onVoiceChanged={loadVoiceAndKv}
                      />
                    ))}
                  </div>
                </div>
              ))}
            </div>

            {remainingCount > 0 ? (
              <div ref={sentinelRef} className="klar-conv-loadmore">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => setVisibleCount((prev) => Math.min(items.length, prev + PAGE_SIZE))}
                >
                  <ChevronDownIcon className="size-3.5" aria-hidden="true" />
                  {de
                    ? `Weitere ${Math.min(PAGE_SIZE, remainingCount)} von ${remainingCount} älteren Einträgen laden`
                    : `Load ${Math.min(PAGE_SIZE, remainingCount)} more of ${remainingCount} older turns`}
                </Button>
              </div>
            ) : items.length > PAGE_SIZE ? (
              <p className="caption text-center m-0 py-2">
                {de
                  ? `Alle ${items.length} Einträge geladen`
                  : `All ${items.length} turns loaded`}
              </p>
            ) : null}
          </div>
        </div>
      ) : null}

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
