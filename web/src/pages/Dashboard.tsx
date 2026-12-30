import { MicIcon, SparklesIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useState } from "react";
import { api, type VoiceHealthSummary } from "../api";
import { AreaTrend, Bars, DecisionMix, Donut, LlmMix, type MixRow } from "../components/charts";
import { Empty } from "../components/common";
import { DecisionBadge } from "../components/DecisionBadge";
import { lotseCopy } from "../components/lotse/lotseCopy";
import { Snackbar } from "../components/Snackbar";
import { askLotse } from "../components/lotse/lotseAsk";
import { DashboardHero } from "../components/telemetry/DashboardHero";
import { SpeedCompareStrip } from "../components/telemetry/SpeedCompareStrip";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { WhyDrawer, canJournalReplay, journalHeard, whyThisBand } from "../components/WhyDrawer";
import { fill, inboxReason, type Messages } from "../i18n";
import type { ApplyRow, ConversationTurn, Dashboard as DashboardData, Locale } from "../types";

const ResultMetricsCard = lazy(async () => {
  const mod = await import("../components/ResultMetricsCard");
  return { default: mod.ResultMetricsCard };
});

const CorrelationSuite = lazy(async () => {
  const mod = await import("../components/telemetry/CorrelationSuite");
  return { default: mod.CorrelationSuite };
});

function llmKindLabel(key: "refine" | "assist" | "chat", t: Messages): string {
  switch (key) {
    case "refine":
      return t.llmKindRefine;
    case "assist":
      return t.llmKindAssist;
    case "chat":
      return t.llmKindChat;
    default: {
      const exhaustive: never = key;
      return exhaustive;
    }
  }
}

const MISS = new Set(["chat", "reject", "clarify"]);
const MIX_LEGEND = [
  { key: "execute", color: "var(--high)" },
  { key: "confirm", color: "var(--primary)" },
  { key: "clarify", color: "var(--medium)" },
  { key: "reject", color: "var(--danger)" },
  { key: "chat", color: "var(--cyan)" },
] as const;

const LLM_LEGEND = [
  { key: "refine", color: "var(--chart-1)" },
  { key: "assist", color: "var(--chart-2)" },
  { key: "chat", color: "var(--chart-5)" },
] as const;

function trySentences(rooms: DashboardData["rooms"], t: Messages): string[] {
  const room = rooms[0]?.name || t.tryRoom;
  return [fill(t.tryOn, { room }), t.tryLock, t.tryTime, t.tryNight, t.tryUndo];
}

function mixFrom(turns: ConversationTurn[]): MixRow[] {
  const byDay = new Map<string, MixRow>();
  for (const turn of turns) {
    const day = new Date(turn.ts_ms).toISOString().slice(0, 10);
    const row = byDay.get(day) || { day, execute: 0, confirm: 0, clarify: 0, reject: 0, chat: 0 };
    if (turn.decision === "execute") row.execute += 1;
    else if (turn.decision === "confirm") row.confirm += 1;
    else if (turn.decision === "clarify") row.clarify += 1;
    else if (turn.decision === "reject") row.reject += 1;
    else row.chat += 1;
    byDay.set(day, row);
  }
  return [...byDay.values()].sort((a, b) => a.day.localeCompare(b.day)).slice(-7);
}

function applyKey(rows: ApplyRow[]): string {
  return rows.map((row) => `${row.entity_id}:${row.after}`).join("|");
}

function resolveLast(passed: ConversationTurn | null | undefined, turns: ConversationTurn[]): ConversationTurn | null {
  const fromTurns = turns.at(-1) ?? null;
  if (passed === undefined) return fromTurns;
  if (!passed) return fromTurns;
  if (!fromTurns) return passed;
  return (fromTurns.ts_ms || 0) >= (passed.ts_ms || 0) ? fromTurns : passed;
}

export function DashboardPage({
  data,
  t,
  locale,
  dismissed,
  onReplay,
  onApply,
  onOpenCalibrate,
  onOpenVoice,
  voiceHealth,
  canApply,
  lastTurn,
  journalTurns,
  live,
  onTeach,
  parseLanguage,
}: {
  data: DashboardData;
  t: Messages;
  locale: Locale;
  parseLanguage?: string;
  dismissed: string[];
  onReplay: (text: string) => void;
  onApply: () => void;
  onOpenCalibrate: () => void;
  onOpenVoice?: () => void;
  voiceHealth?: VoiceHealthSummary | null;
  canApply: boolean;
  lastTurn?: ConversationTurn | null;
  /** Live journal from App when available (6.7). */
  journalTurns?: ConversationTurn[];
  live?: boolean;
  onTeach?: (text: string) => void;
}) {
  const [localTurns, setLocalTurns] = useState<ConversationTurn[]>([]);
  const turns = journalTurns ?? localTurns;
  const [busy, setBusy] = useState(false);
  const [overlay, setOverlay] = useState<DashboardData | null>(null);
  const [applyRows, setApplyRows] = useState<ApplyRow[]>([]);
  const [applyNotice, setApplyNotice] = useState<"ready" | "undone" | "failed" | null>(null);
  const [applyBusy, setApplyBusy] = useState(false);
  const [hiddenApply, setHiddenApply] = useState("");
  const [whyOpen, setWhyOpen] = useState(false);
  const [undoSpeech, setUndoSpeech] = useState("");
  const view = overlay ?? data;

  useEffect(() => {
    setOverlay(null);
  }, [data]);

  useEffect(() => {
    if (journalTurns) return;
    let alive = true;
    const load = () => {
      api.conversations()
        .then((rows) => {
          if (alive) setLocalTurns(Array.isArray(rows) ? rows : []);
        })
        .catch(() => undefined);
      api.lastTurn()
        .then((row) => {
          if (!alive || !row) return;
          setLocalTurns((prev) => {
            const list = Array.isArray(prev) ? prev : [];
            if (list.some((item) => item.ts_ms === row.ts_ms && item.conversation_id === row.conversation_id)) return list;
            return [...list, row];
          });
        })
        .catch(() => undefined);
    };
    load();
    const timer = window.setInterval(load, 15_000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [view.traffic.total, journalTurns]);

  useEffect(() => {
    let cancelled = false;
    api.ui().then((next) => {
      if (cancelled || next.last_apply.length === 0) return;
      setApplyRows(next.last_apply);
      setApplyNotice("ready");
    }).catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [data]);

  const mix = useMemo(() => mixFrom(turns), [turns]);
  const llm = view.llm;
  const results = view.results;
  const llmDecided = (llm?.accepted ?? 0) + (llm?.rejected ?? 0);
  const llmAcceptRate = llmDecided > 0 ? Math.round(((llm?.accepted ?? 0) / llmDecided) * 100) : null;
  const inbox = view.assignment.filter((row) => row.confidence !== "high" && !dismissed.includes(row.entity_id));
  const last = resolveLast(lastTurn, turns);
  const heard = last ? journalHeard(last) : "";
  const canReplay = last ? canJournalReplay(last) : false;
  const canTeach = Boolean(last && MISS.has(last.decision) && heard);
  const leftoverMiss = inbox.length > 0 || canTeach;
  const samples = trySentences(view.rooms, t);
  const lCopy = lotseCopy(locale);

  const totalTurns = results?.total ?? (turns.length || view.traffic.total);
  const latency = results?.latency_us;
  const activeLang = parseLanguage || locale || "en";

  const undoLast = async () => {
    setBusy(true);
    try {
      const out = await api.parse(t.tryUndo, activeLang, last?.conversation_id || undefined);
      if (!journalTurns) {
        const next = await api.conversations();
        setLocalTurns(Array.isArray(next) ? next : []);
      }
      if (out.speech) setApplyNotice(null);
      setUndoSpeech(out.speech || "");
    } catch (err) {
      setUndoSpeech(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const undoApply = async () => {
    setApplyBusy(true);
    try {
      await api.undoApply();
      setApplyRows([]);
      setApplyNotice("undone");
      const next = await api.dashboard();
      setOverlay(next);
    } catch {
      setApplyNotice("failed");
    } finally {
      setApplyBusy(false);
    }
  };

  const snackbar = applyNotice === "ready" && applyRows.length > 0 && applyKey(applyRows) !== hiddenApply
    ? { message: fill(t.applyDone, { count: String(applyRows.length) }), tone: "default" as const, action: true }
    : applyNotice === "undone"
      ? { message: t.applyUndone, tone: "default" as const, action: false }
      : applyNotice === "failed"
        ? { message: t.applyUndoFailed, tone: "danger" as const, action: false }
        : null;

  return (
    <div className="page">
      <DashboardHero
        view={view}
        t={t}
        locale={locale}
        activeLang={activeLang}
        samples={samples}
        totalTurns={totalTurns}
        live={live}
        canApply={canApply}
        onApply={onApply}
        onReplay={onReplay}
        onOpenCalibrate={onOpenCalibrate}
      />

      {voiceHealth && onOpenVoice ? (
        <Card className="mb-4 klar-surface-card">
          <CardContent className="flex flex-wrap items-center justify-between gap-3 py-3">
            <div className="flex flex-wrap items-center gap-2.5 text-sm">
              <MicIcon className="size-4 text-primary" />
              <span className="font-medium">Klar Voice</span>
              <Badge variant={voiceHealth.wyoming_stt_up ? "secondary" : "outline"} className="gap-1.5 text-xs">
                <span className={`size-2 rounded-full ${voiceHealth.wyoming_stt_up ? "bg-emerald-500" : "bg-rose-500"}`} />
                {voiceHealth.wyoming_stt_up ? "Wyoming STT" : "Offline"}
              </Badge>
              <Badge variant="outline" className="text-xs mono">
                {voiceHealth.enrolled_people} {locale.toLowerCase().startsWith("de") ? "Stimmen" : "voices"} · {voiceHealth.satellites}{" "}
                {locale.toLowerCase().startsWith("de") ? "Satelliten" : "sats"}
              </Badge>
              {voiceHealth.voxlock_loaded ? <Badge variant="default" className="text-xs">VoxLock v2</Badge> : null}
            </div>
            <Button variant="outline" size="sm" type="button" onClick={onOpenVoice}>
              {t.voice} →
            </Button>
          </CardContent>
        </Card>
      ) : null}

      {last ? (
        <Card className="mb-4 klar-surface-card">
          <CardHeader className="flex flex-col items-stretch justify-between gap-4 sm:flex-row sm:items-start">
            <div className="flex min-w-0 flex-1 flex-col gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <CardTitle>{t.lastTurn}</CardTitle>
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
                {last.preferred_area ? <span className="chip">{t.heardIn}: {last.preferred_area}</span> : null}
              </div>
              {heard ? <p className="heard-quote">{heard}</p> : <p className="muted m-0">—</p>}
              {last.speech ? <div className="speech-box"><p className="muted m-0">{last.speech}</p></div> : null}
            </div>
            <div className="flex flex-wrap gap-2">
              <Button variant="ghost" size="sm" type="button" onClick={() => setWhyOpen(true)}>{whyThisBand(t)}</Button>
              <Button variant="ghost" size="sm" type="button" onClick={() => onReplay(heard)} disabled={!canReplay}>{t.inLab}</Button>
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
              <Button variant="outline" size="sm" type="button" onClick={() => void undoLast()} disabled={busy}>{t.undoLastCommand}</Button>
            </div>
          </CardHeader>
          {undoSpeech ? <CardContent><p className="muted" role="status">{undoSpeech}</p></CardContent> : null}
        </Card>
      ) : null}

      {leftoverMiss ? (
        <Card className="mb-4 card-attention">
          <CardContent className="flex flex-col gap-3">
            {inbox.length > 0 ? (
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h2>{view.counts.leftover} {t.needsWork}</h2>
                  <p className="muted m-0">{inbox[0]?.name} · {(inbox[0]?.reasons ?? []).map((reason) => inboxReason(reason, t)).join(", ")}</p>
                </div>
                <div className="flex flex-wrap gap-2">
                  <Button variant="ghost" size="sm" type="button" onClick={() => askLotse(t.trainerPromptGaps)}>
                    <SparklesIcon data-icon="inline-start" className="size-3.5" />
                    {lCopy.askLotse}
                  </Button>
                  <Button variant="outline" size="sm" type="button" onClick={onOpenCalibrate}>{t.calibrate}</Button>
                </div>
              </div>
            ) : null}
            {canTeach ? (
              <div className="flex flex-wrap gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  type="button"
                  disabled={!heard}
                  onClick={() => {
                    if (heard) onTeach?.(heard);
                  }}
                >
                  {t.rememberAsPhrase}
                </Button>
                <Button variant="ghost" size="sm" type="button" onClick={() => onReplay(heard)} disabled={!canReplay}>{t.inLab}</Button>
              </div>
            ) : null}
          </CardContent>
        </Card>
      ) : null}

      <Suspense fallback={null}>
        <CorrelationSuite results={results} locale={locale} />
      </Suspense>

      <section className="grid grid-cols-1 gap-4 md:grid-cols-2 mb-4">
        <Card className="overflow-visible klar-surface-card">
          <CardHeader>
            <CardTitle>{t.decisionMix}</CardTitle>
            <CardDescription>{t.mixCaption}</CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-3">
            <DecisionMix data={mix} unit={t.unitsTurns} />
            <div className="flex flex-wrap gap-2">
              {MIX_LEGEND.map((item) => (
                <span className="chip text-foreground" key={item.key}>
                  <span className="size-2.5 rounded-sm" style={{ background: item.color }} />
                  {item.key}
                </span>
              ))}
            </div>
          </CardContent>
        </Card>
        <Card className="overflow-visible klar-surface-card">
          <CardHeader>
            <CardTitle>{t.coverage}</CardTitle>
            <CardDescription>{t.coverageCaption}</CardDescription>
          </CardHeader>
          <CardContent>
            <Bars
              data={[
                { label: t.coverageGraph, value: view.coverage.all },
                { label: t.coverageAssist, value: view.coverage.assist },
                { label: t.coverageReady, value: view.coverage.high },
                { label: t.coverageOpen, value: view.coverage.leftover },
              ]}
              unit={t.unitsPercent}
            />
          </CardContent>
        </Card>
        <Card className="overflow-visible klar-surface-card">
          <CardHeader>
            <CardTitle>{t.confidence}</CardTitle>
          </CardHeader>
          <CardContent>
            <Donut high={view.counts.high} medium={view.counts.medium} low={view.counts.low} readyLabel={t.coverageReady} />
          </CardContent>
        </Card>
        <Card className="overflow-visible klar-surface-card">
          <CardHeader>
            <CardTitle>{t.rooms}</CardTitle>
          </CardHeader>
          <CardContent>
            <Bars data={view.rooms.slice(0, 8).map((room) => ({ label: room.name, value: room.inbox }))} />
          </CardContent>
        </Card>
        <Card className="overflow-visible klar-surface-card">
          <CardHeader>
            <CardTitle>{t.recordings}</CardTitle>
          </CardHeader>
          <CardContent>
            <AreaTrend data={view.traffic.by_day} unit={t.unitsTurns} />
          </CardContent>
        </Card>
        <Card className="overflow-visible klar-surface-card">
          <CardHeader>
            <CardTitle>{t.recent}</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-2">
            {turns.length === 0 ? <Empty text={t.emptyBundle} /> : null}
            {turns.slice(-6).reverse().map((row) => {
              const line = journalHeard(row);
              return (
                <div className="recent-row" key={`${row.conversation_id}-${row.ts_ms}`}>
                  <div className="flex items-center gap-2 min-w-0">
                    <DecisionBadge decision={row.decision} />
                    <span className="truncate">{line || row.decision}</span>
                  </div>
                  <Button variant="ghost" size="sm" type="button" onClick={() => onReplay(line)} disabled={!canJournalReplay(row)}>{t.replay}</Button>
                </div>
              );
            })}
          </CardContent>
        </Card>
      </section>

      <Suspense fallback={null}>
        <ResultMetricsCard results={results} t={t} locale={locale} />
      </Suspense>

      <Card className="mb-4 overflow-visible klar-surface-card">
        <CardHeader>
          <CardTitle>{t.llmCalls}</CardTitle>
          <CardDescription>{t.llmCallsCaption}</CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          <SpeedCompareStrip latency={latency} llm={llm} locale={locale} />
          {!llm || llm.calls === 0 ? <Empty text={t.llmNoCalls} /> : (
            <>
              <LlmMix data={llm.by_day} unit={t.unitsTurns} />
              <div className="flex flex-wrap gap-2">
                {LLM_LEGEND.map((item) => (
                  <span className="chip text-foreground" key={item.key}>
                    <span className="size-2.5 rounded-sm" style={{ background: item.color }} />
                    {llmKindLabel(item.key, t)}
                  </span>
                ))}
              </div>
              <div className="flex flex-wrap gap-3 text-sm">
                <span>{t.llmErrors}: {llm.errors}</span>
                {llmAcceptRate !== null ? <span>{t.llmAcceptRate}: {llmAcceptRate}{t.unitsPercent}</span> : null}
              </div>
              {(llm.p50_ms != null || llm.p90_ms != null) ? (
                <>
                  <h3 className="text-sm font-medium">{t.llmLatency}</h3>
                  <Bars
                    data={[
                      { label: "p50", value: llm.p50_ms ?? 0 },
                      { label: "p90", value: llm.p90_ms ?? 0 },
                    ]}
                    unit={t.unitsMs}
                  />
                  <p className="caption">{t.llmLatencyCaption}</p>
                </>
              ) : null}
              {llm.tokens ? (
                <>
                  <h3 className="text-sm font-medium">{t.llmTokens}</h3>
                  <Bars
                    data={[
                      { label: "prompt", value: llm.tokens.prompt },
                      { label: "completion", value: llm.tokens.completion },
                      { label: "total", value: llm.tokens.total },
                    ]}
                    unit={t.llmTokens}
                  />
                  <p className="caption">{t.llmTokensCaption}</p>
                </>
              ) : null}
            </>
          )}
        </CardContent>
      </Card>

      {whyOpen && last ? <WhyDrawer turn={last} t={t} onClose={() => setWhyOpen(false)} /> : null}
      {snackbar ? (
        <Snackbar
          message={snackbar.message}
          tone={snackbar.tone}
          dismissLabel={t.close}
          onDismiss={() => {
            if (applyNotice === "ready") setHiddenApply(applyKey(applyRows));
            setApplyNotice(null);
          }}
          action={snackbar.action ? (
            <Button variant="ghost" type="button" onClick={() => void undoApply()} disabled={applyBusy}>{t.undo}</Button>
          ) : null}
        />
      ) : null}
    </div>
  );
}
