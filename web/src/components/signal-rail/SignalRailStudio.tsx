import {
  ArrowDownIcon,
  ArrowUpIcon,
  BlocksIcon,
  ChevronRightIcon,
  CpuIcon,
  HistoryIcon,
  LayersIcon,
  PowerIcon,
  RotateCcwIcon,
  ShieldCheckIcon,
  SparklesIcon,
  Wand2Icon,
  ZapIcon,
} from "lucide-react";
import { useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { fill, type Messages } from "../../i18n";
import { DecisionBadge } from "../DecisionBadge";
import { askLotse } from "../lotse/lotseAsk";
import { upsertMatchControl } from "../MatchLane";
import { PolicyPath, type PolicyLane } from "../PolicyPath";
import { TEACH_HEARD_KEY, TEACH_INTENT_KEY } from "../TeachFromMiss";
import { formatLatencyUs, totalTraceUs } from "../telemetry/telemetryCopy";
import type { EvaluateOut, Locale, MatchCatalogRow, MatchControl } from "../../types";
import { MATCHER_META, signalRailCopy, type MatcherPhase } from "./signalRailCopy";

type PhaseFilter = "all" | MatcherPhase;

const PHASE_ORDER: PhaseFilter[] = ["all", "specialists", "scenes", "rooms", "grounding", "session"];

function phaseLabel(filter: PhaseFilter, copy: ReturnType<typeof signalRailCopy>): string {
  switch (filter) {
    case "all":
      return copy.phaseAll;
    case "specialists":
      return copy.phaseSpecialists;
    case "scenes":
      return copy.phaseScenes;
    case "rooms":
      return copy.phaseRooms;
    case "grounding":
      return copy.phaseGrounding;
    case "session":
      return copy.phaseSession;
    default: {
      const _never: never = filter;
      return _never;
    }
  }
}

export function SignalRailStudio({
  t,
  locale,
  catalog,
  controls,
  selectedMatch,
  customCount,
  houseCount,
  evalText,
  evalOut,
  evalBusy,
  canPreview,
  previewBusy,
  previewHits,
  onEvalTextChange,
  onRunEval,
  onPreview,
  onSelectMatch,
  onChangeControls,
  onSelectLane,
  onOpenPatterns,
}: {
  t: Messages;
  locale: Locale;
  catalog: MatchCatalogRow[];
  controls: MatchControl[];
  selectedMatch: number;
  customCount: number;
  houseCount: number;
  evalText: string;
  evalOut: EvaluateOut | null;
  evalBusy: boolean;
  canPreview: boolean;
  previewBusy: boolean;
  previewHits: { matched: number; scanned: number; with_text: number } | null;
  onEvalTextChange: (next: string) => void;
  onRunEval: (text?: string) => void;
  onPreview: () => void;
  onSelectMatch: (index: number) => void;
  onChangeControls: (next: MatchControl[]) => void;
  onSelectLane: (lane: PolicyLane, id?: string) => void;
  onOpenPatterns: () => void;
}) {
  const copy = signalRailCopy(locale);
  const de = locale === "de";
  const [phase, setPhase] = useState<PhaseFilter>("all");

  const samples = de
    ? ["Mach das Licht im Wohnzimmer an", "Stelle einen Timer auf 5 Minuten", "Schließe die Rollläden"]
    : ["Turn on the light in the living room", "Set a timer for 5 minutes", "Close the blinds"];

  const controlById = useMemo(() => new Map(controls.map((row) => [row.id, row])), [controls]);

  const activeCount = useMemo(
    () => catalog.filter((row) => controlById.get(row.id)?.enabled ?? true).length,
    [catalog, controlById],
  );

  const trace = evalOut?.outcome.policy_trace;
  const winnerId = trace?.match?.id;
  const discardedById = useMemo(() => {
    const map = new Map<string, { score: number; reason: string }>();
    for (const row of trace?.discarded ?? []) {
      map.set(row.id, { score: row.score, reason: row.reason });
    }
    return map;
  }, [trace?.discarded]);

  const primaryIntent = evalOut?.outcome.plan?.steps?.[0]?.intent
    ?? evalOut?.outcome.candidates?.[0]?.plan?.steps?.[0]?.intent;
  const parseUs = totalTraceUs(evalOut?.outcome.trace?.stages);
  const spokenTokens = useMemo(
    () => evalText.trim().split(/\s+/).filter(Boolean).slice(0, 12),
    [evalText],
  );

  const orderedCatalog = useMemo(() => {
    return catalog
      .map((row, index) => {
        const ctrl = controlById.get(row.id);
        const enabled = ctrl?.enabled ?? true;
        const precedence = ctrl?.precedence ?? row.precedence;
        const meta = MATCHER_META[row.id];
        return { row, index, enabled, precedence, meta };
      })
      .filter((entry) => phase === "all" || entry.meta?.phase === phase)
      .sort((a, b) => a.precedence - b.precedence || a.index - b.index);
  }, [catalog, controlById, phase]);

  const customWon = winnerId === "custom_pattern" || winnerId === "custom_sentence";

  const createNoCodeFromTrace = () => {
    const text = evalText.trim();
    if (text) {
      try {
        window.sessionStorage.setItem(TEACH_HEARD_KEY, text);
        if (primaryIntent?.name) window.sessionStorage.setItem(TEACH_INTENT_KEY, primaryIntent.name);
      } catch {
        /* ignore */
      }
    }
    onOpenPatterns();
  };

  return (
    <section className="klar-rail-stage mb-5" aria-label={copy.railTitle}>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2 mb-1">
            <span className="klar-kicker flex items-center gap-1.5">
              <CpuIcon className="size-3.5 text-primary" aria-hidden="true" />
              {copy.railTitle}
            </span>
            <span className="chip">{copy.activeCount.replace("{n}", String(activeCount))}</span>
            <span className="chip">{copy.customCount.replace("{n}", String(customCount))}</span>
          </div>
          <p className="muted text-xs m-0">{copy.railSub}</p>
        </div>
        <button type="button" className="klar-mini-btn is-primary" onClick={onOpenPatterns}>
          <BlocksIcon className="size-3.5" />
          {copy.builderTitle}
        </button>
      </div>

      {/* Live X-Ray bar */}
      <form
        className="klar-hero-form"
        onSubmit={(ev) => {
          ev.preventDefault();
          onRunEval();
        }}
      >
        <ZapIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
        <input
          type="text"
          className="klar-hero-input"
          value={evalText}
          onChange={(ev) => onEvalTextChange(ev.target.value)}
          placeholder={copy.xrayPlaceholder}
          aria-label={copy.xrayPlaceholder}
        />
        <Button type="submit" size="sm" disabled={evalBusy || !evalText.trim()}>
          {evalBusy ? copy.xrayRunning : copy.xrayRun}
        </Button>
      </form>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="klar-hero-samples">
          {samples.map((sample) => (
            <button
              key={sample}
              type="button"
              className="klar-sample-pill"
              onClick={() => {
                onEvalTextChange(sample);
                onRunEval(sample);
              }}
            >
              {sample}
            </button>
          ))}
        </div>
        {canPreview ? (
          <button
            type="button"
            className="klar-mini-btn"
            disabled={previewBusy}
            onClick={onPreview}
          >
            <HistoryIcon className="size-3.5" aria-hidden="true" />
            {t.previewRuleTurns}
          </button>
        ) : null}
      </div>

      {previewHits ? (
        <p className="muted text-xs m-0" role="status">
          {fill(t.previewRuleTurnsResult, {
            n: String(previewHits.matched),
            total: String(previewHits.scanned),
            text: String(previewHits.with_text),
          })}
        </p>
      ) : null}

      {/* 5-Stage Visual Signal-Rail */}
      <div className="klar-rail-track" role="list" aria-label={copy.railTitle}>
        <div className={`klar-rail-node${spokenTokens.length ? " is-lit" : ""}`} role="listitem">
          <span className="klar-rail-step">{copy.stageInput}</span>
          <div className="flex flex-wrap gap-1 mt-1">
            {spokenTokens.length > 0 ? (
              spokenTokens.slice(0, 5).map((tok, i) => (
                <span key={`${tok}-${i}`} className="chip text-[11px]">{tok}</span>
              ))
            ) : (
              <span className="text-xs text-muted-foreground">—</span>
            )}
          </div>
        </div>

        <ChevronRightIcon className="klar-rail-arrow size-4" aria-hidden="true" />

        <button
          type="button"
          className={`klar-rail-node text-start${customWon ? " is-winner" : customCount > 0 ? " is-lit" : ""}`}
          onClick={onOpenPatterns}
        >
          <span className="klar-rail-step flex items-center gap-1">
            <BlocksIcon className="size-3" />
            {copy.stageNoCode}
          </span>
          <strong className="text-xs font-mono mt-1">
            {customWon ? winnerId : copy.customCount.replace("{n}", String(customCount))}
          </strong>
        </button>

        <ChevronRightIcon className="klar-rail-arrow size-4" aria-hidden="true" />

        <button
          type="button"
          className={`klar-rail-node text-start${winnerId && !customWon ? " is-winner" : ""}`}
          onClick={() => onSelectLane("match", winnerId)}
        >
          <span className="klar-rail-step flex items-center gap-1">
            <LayersIcon className="size-3" />
            {copy.stageMatchers}
          </span>
          <strong className="text-xs font-mono mt-1">
            {winnerId && !customWon ? winnerId : copy.activeCount.replace("{n}", String(activeCount))}
          </strong>
          {trace?.match && !customWon ? (
            <span className="text-[11px] text-muted-foreground">{Math.round(trace.match.score * 100)}%</span>
          ) : null}
        </button>

        <ChevronRightIcon className="klar-rail-arrow size-4" aria-hidden="true" />

        <button
          type="button"
          className={`klar-rail-node text-start${trace?.seed?.id ? " is-winner" : ""}`}
          onClick={() => onSelectLane("language", trace?.seed?.id)}
        >
          <span className="klar-rail-step">{copy.stageLexicon}</span>
          <strong className="text-xs font-mono mt-1">{trace?.seed?.id || copy.packsBadge}</strong>
        </button>

        <ChevronRightIcon className="klar-rail-arrow size-4" aria-hidden="true" />

        <button
          type="button"
          className={`klar-rail-node text-start${evalOut ? " is-winner" : ""}`}
          onClick={() => onSelectLane("house", trace?.house?.id || trace?.matched_rule || undefined)}
        >
          <span className="klar-rail-step flex items-center gap-1">
            <ShieldCheckIcon className="size-3" />
            {copy.stageBand}
          </span>
          <div className="flex items-center gap-1.5 mt-1">
            {evalOut ? (
              <DecisionBadge decision={evalOut.outcome.decision.type} />
            ) : (
              <strong className="text-xs font-mono">{copy.houseRulesCount(houseCount)}</strong>
            )}
            {evalOut ? <span className="mono text-[11px]">{formatLatencyUs(parseUs)}</span> : null}
          </div>
        </button>
      </div>

      {/* Live X-Ray readout */}
      {evalOut ? (
        <div className="klar-hero-result" data-band={evalOut.outcome.decision.type} role="status">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1.5">
              <DecisionBadge decision={evalOut.outcome.decision.type} />
              {primaryIntent ? <span className="chip intent">{primaryIntent.name}</span> : null}
              {primaryIntent?.slots?.slice(0, 5).map((slot) => (
                <span key={`${slot.name}-${slot.value}`} className="chip slot-chip">
                  {slot.name}={slot.value}
                </span>
              ))}
              {winnerId ? <span className="chip">{winnerId}</span> : null}
              <span className="mono text-xs">{formatLatencyUs(parseUs)}</span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button type="button" className="klar-mini-btn is-primary" onClick={createNoCodeFromTrace}>
                <Wand2Icon className="size-3.5" />
                {copy.turnIntoPattern}
              </button>
              <button
                type="button"
                className="klar-mini-btn"
                onClick={() => askLotse(`"${evalText.trim()}" → ${evalOut.outcome.decision.type} via ${winnerId ?? "none"}`)}
              >
                <SparklesIcon className="size-3.5" />
                {copy.askLotse}
              </button>
            </div>
          </div>
          {evalOut.speech_variant || evalOut.outcome.speech ? (
            <p className="text-sm font-medium m-0 mt-1.5">{evalOut.speech_variant || evalOut.outcome.speech}</p>
          ) : null}
          {trace ? (
            <div className="mt-2">
              <PolicyPath t={t} trace={trace} onSelect={onSelectLane} />
            </div>
          ) : null}
          {evalOut.warnings?.length ? (
            <p className="text-xs text-amber-400 m-0 mt-1.5">{t.matchDisableWarning}</p>
          ) : null}
        </div>
      ) : null}

      {/* Phase filter + 24 Matcher visual rail */}
      <div id="klar-matcher-rail" className="flex flex-wrap items-center justify-between gap-2 pt-1">
        <div className="klar-segmented" role="tablist" aria-label={copy.stageMatchers}>
          {PHASE_ORDER.map((item) => (
            <button
              key={item}
              type="button"
              role="tab"
              aria-selected={phase === item}
              className={phase === item ? "is-active" : ""}
              onClick={() => setPhase(item)}
            >
              {phaseLabel(item, copy)}
            </button>
          ))}
        </div>
        {controls.length > 0 ? (
          <div className="flex items-center gap-2">
            <span className="chip">{copy.overrideCount.replace("{n}", String(controls.length))}</span>
            <button
              type="button"
              className="klar-mini-btn"
              onClick={() => onChangeControls([])}
            >
              <RotateCcwIcon className="size-3" aria-hidden="true" />
              {copy.resetAllMatchers}
            </button>
          </div>
        ) : null}
      </div>

      <div className="klar-matcher-grid">
        {orderedCatalog.map(({ row, index, enabled, precedence, meta }) => {
          const isWinner = winnerId === row.id;
          const discarded = discardedById.get(row.id);
          const isSelected = index === selectedMatch;
          const isModified = controlById.has(row.id);
          const title = meta ? (de ? meta.labelDe : meta.labelEn) : row.id;
          const desc = meta ? (de ? meta.descDe : meta.descEn) : "";
          const phaseClass = meta ? `phase-${meta.phase}` : "phase-session";

          return (
            <div
              key={row.id}
              className={`klar-matcher-card ${phaseClass}${isWinner ? " is-winner" : ""}${discarded ? " is-discarded" : ""}${!enabled ? " is-off" : ""}${isSelected ? " is-selected" : ""}${isModified ? " is-modified" : ""}`}
            >
              <button
                type="button"
                className="klar-matcher-main text-start"
                onClick={() => {
                  onSelectMatch(index);
                  onSelectLane("match", row.id);
                }}
              >
                <div className="flex items-center justify-between gap-1.5 w-full">
                  <span className="font-semibold text-xs truncate">{title}</span>
                  <div className="flex items-center gap-1 shrink-0">
                    {isWinner ? <span className="klar-corr-pill is-low">{copy.winnerBadge}</span> : null}
                    {!enabled ? <span className="klar-corr-pill is-high">{copy.disabledBadge}</span> : null}
                    {isModified && enabled ? <span className="klar-corr-pill is-mid">{copy.modifiedBadge}</span> : null}
                    <span className="mono text-[10px] text-muted-foreground">P{precedence}</span>
                  </div>
                </div>
                <span className="text-[11px] text-muted-foreground line-clamp-1">{desc}</span>
                <div className="flex items-center justify-between gap-2 w-full mt-1">
                  <span className="mono text-[10px] opacity-75 truncate">{row.id}</span>
                  {discarded ? (
                    <span className="text-[10px] text-amber-400 truncate">
                      {discarded.reason} · {Math.round(discarded.score * 100)}%
                    </span>
                  ) : null}
                </div>
              </button>

              <div className="klar-matcher-actions">
                <button
                  type="button"
                  className="klar-icon-micro"
                  aria-label={`${copy.priorityUp}: ${row.id}`}
                  disabled={precedence <= 0}
                  onClick={() =>
                    onChangeControls(
                      upsertMatchControl(controls, catalog, row.id, { precedence: Math.max(0, precedence - 1) }),
                    )
                  }
                >
                  <ArrowUpIcon className="size-3" />
                </button>
                <button
                  type="button"
                  className="klar-icon-micro"
                  aria-label={`${copy.priorityDown}: ${row.id}`}
                  onClick={() =>
                    onChangeControls(
                      upsertMatchControl(controls, catalog, row.id, { precedence: precedence + 1 }),
                    )
                  }
                >
                  <ArrowDownIcon className="size-3" />
                </button>
                <button
                  type="button"
                  className={`klar-icon-micro${enabled ? " is-on" : ""}`}
                  aria-label={`${copy.toggleMatcher}: ${row.id}`}
                  aria-pressed={enabled}
                  onClick={() =>
                    onChangeControls(upsertMatchControl(controls, catalog, row.id, { enabled: !enabled }))
                  }
                >
                  <PowerIcon className="size-3" />
                </button>
                {isModified ? (
                  <button
                    type="button"
                    className="klar-icon-micro"
                    aria-label={`${copy.resetMatcher}: ${row.id}`}
                    onClick={() =>
                      onChangeControls(
                        upsertMatchControl(controls, catalog, row.id, { enabled: true, precedence: undefined }),
                      )
                    }
                  >
                    <RotateCcwIcon className="size-3" />
                  </button>
                ) : null}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
