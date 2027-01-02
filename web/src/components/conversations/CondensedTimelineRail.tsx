import { ArrowUpIcon, AudioLinesIcon, ShieldCheckIcon, ZapIcon } from "lucide-react";
import { useEffect, useRef } from "react";
import { journalHeard } from "../WhyDrawer";
import type { UnifiedTimelineItem } from "../../lib/correlateTimeline";

export type CondensedDayGroup = {
  key: string;
  label: string;
  firstIndex: number;
  rows: { item: UnifiedTimelineItem; globalIndex: number }[];
};

function decisionColor(decision: string): string {
  if (decision === "execute") return "var(--high)";
  if (decision === "confirm") return "var(--brand)";
  if (decision === "clarify") return "var(--medium)";
  if (decision === "reject" || decision === "error") return "var(--danger)";
  return "var(--cyan)";
}

function escapeAttr(val: string): string {
  if (typeof CSS !== "undefined" && typeof CSS.escape === "function") {
    return CSS.escape(val);
  }
  return val.replace(/["\\]/g, "\\$&");
}

function shortTime(tsMs: number, locale: string): string {
  if (!Number.isFinite(tsMs) || tsMs <= 0) return "—";
  return new Date(tsMs).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
}

export function CondensedTimelineRail({
  groups,
  totalCount,
  visibleCount,
  activeKey,
  locale,
  onJumpToItem,
  onJumpTop,
  compact = false,
}: {
  groups: CondensedDayGroup[];
  totalCount: number;
  visibleCount: number;
  activeKey: string | null;
  locale: string;
  onJumpToItem: (index: number, key: string) => void;
  onJumpTop: () => void;
  compact?: boolean;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const listRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!activeKey || !listRef.current) return;
    const node = listRef.current.querySelector<HTMLElement>(`[data-rail-key="${escapeAttr(activeKey)}"]`);
    if (node) {
      node.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }, [activeKey]);

  return (
    <aside className={`klar-conv-rail${compact ? " is-sheet" : ""}`} aria-label={de ? "Kompakte Zeitachse" : "Condensed timeline"}>
      <div className="klar-conv-rail-head">
        <div className="min-w-0">
          <div className="text-xs font-semibold text-foreground tracking-tight">
            {de ? "Schnellsprung" : "Quick Jumps"}
          </div>
          <div className="mono text-[10px] text-muted-foreground">
            {Math.min(visibleCount, totalCount)} / {totalCount} {de ? "Einträge" : "turns"}
          </div>
        </div>
        <button
          type="button"
          className="klar-conv-rail-top"
          onClick={onJumpTop}
          title={de ? "Zum neuesten Eintrag" : "Jump to latest"}
        >
          <ArrowUpIcon className="size-3" aria-hidden="true" />
          <span>{de ? "Neu" : "Latest"}</span>
        </button>
      </div>

      <div ref={listRef} className="klar-conv-rail-scroll">
        {groups.map((group) => (
          <div key={group.key} className="klar-conv-rail-day">
            <button
              type="button"
              className="klar-conv-rail-day-btn"
              onClick={() => {
                const first = group.rows[0];
                if (first) onJumpToItem(first.globalIndex, first.item.key);
              }}
            >
              <span className="truncate">{group.label}</span>
              <span className="mono text-[10px] text-muted-foreground">{group.rows.length}</span>
            </button>

            <div className="klar-conv-rail-items">
              {group.rows.map(({ item, globalIndex }) => {
                const dec = item.turn?.decision ?? (item.session?.summary.rejected ? "reject" : "chat");
                const color = decisionColor(dec);
                const text = item.turn
                  ? journalHeard(item.turn) || item.turn.speech || "—"
                  : item.session?.transcript || "—";
                const spkColor = item.turn?.speaker_color || item.session?.summary.speaker?.color || "";
                const spkName = item.turn?.speaker_name || item.session?.summary.speaker?.name || "";
                const hasTools = Boolean(item.turn?.tool_calls && item.turn.tool_calls.length > 0);
                const hasKv = Boolean(item.turn?.kv_cached_tokens && item.turn.kv_cached_tokens > 0);
                const isActive = activeKey === item.key;

                return (
                  <button
                    key={item.key}
                    type="button"
                    data-rail-key={item.key}
                    className={`klar-conv-rail-row${isActive ? " is-active" : ""}`}
                    onClick={() => onJumpToItem(globalIndex, item.key)}
                    title={`${shortTime(item.ts_ms, locale)}${spkName ? ` · ${spkName}` : ""} · ${text}`}
                  >
                    <span className="klar-conv-rail-dot" style={{ background: color }} aria-hidden="true" />
                    <span className="mono text-[10px] text-muted-foreground tabular shrink-0">
                      {shortTime(item.ts_ms, locale)}
                    </span>
                    {spkColor ? (
                      <span
                        className="size-1.5 rounded-full shrink-0"
                        style={{ background: spkColor }}
                        aria-hidden="true"
                      />
                    ) : null}
                    <span className="klar-conv-rail-text">{text}</span>
                    <span className="klar-conv-rail-icons" aria-hidden="true">
                      {hasKv ? <ZapIcon className="size-2.5 text-amber-400" /> : null}
                      {hasTools ? <ShieldCheckIcon className="size-2.5 text-emerald-400" /> : null}
                      {item.session ? <AudioLinesIcon className="size-2.5 text-primary" /> : null}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </div>
    </aside>
  );
}
