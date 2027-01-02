import { ArrowUpIcon, ListTreeIcon, XIcon } from "lucide-react";
import { useEffect } from "react";
import { CondensedTimelineRail, type CondensedDayGroup } from "./CondensedTimelineRail";

export function MobileTimelineBarAndSheet({
  groups,
  totalCount,
  visibleCount,
  activeKey,
  open,
  onOpenChange,
  locale,
  onJumpToItem,
  onJumpTop,
}: {
  groups: CondensedDayGroup[];
  totalCount: number;
  visibleCount: number;
  activeKey: string | null;
  open: boolean;
  onOpenChange: (next: boolean) => void;
  locale: string;
  onJumpToItem: (index: number, key: string) => void;
  onJumpTop: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");

  useEffect(() => {
    if (!open) return;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") onOpenChange(false);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      document.body.style.overflow = prevOverflow;
      window.removeEventListener("keydown", onKey);
    };
  }, [open, onOpenChange]);

  if (totalCount === 0) return null;

  return (
    <>
      {/* Sticky mobile quick-jump scrubber bar (< 1024px) */}
      <div className="klar-conv-mobile-bar lg:hidden" role="navigation" aria-label={de ? "Schnellsprung" : "Quick jumps"}>
        <button
          type="button"
          className="klar-conv-mobile-trigger"
          onClick={() => onOpenChange(true)}
        >
          <ListTreeIcon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
          <span>{`${de ? "Zeitachse" : "Timeline"} (${totalCount})`}</span>
        </button>

        <div className="klar-conv-mobile-days">
          {groups.map((g) => (
            <button
              key={g.key}
              type="button"
              className="klar-conv-mobile-day-pill"
              onClick={() => {
                const first = g.rows[0];
                if (first) onJumpToItem(first.globalIndex, first.item.key);
              }}
            >
              <span>{g.label}</span>
              <span className="mono text-[10px] opacity-70">{g.rows.length}</span>
            </button>
          ))}
        </div>

        <button
          type="button"
          className="klar-conv-mobile-top"
          onClick={onJumpTop}
          aria-label={de ? "Nach oben" : "Back to top"}
          title={de ? "Nach oben" : "Back to top"}
        >
          <ArrowUpIcon className="size-3.5" aria-hidden="true" />
        </button>
      </div>

      {/* Mobile slide-over Condensed Timeline Sheet */}
      {open ? (
        <div className="klar-conv-sheet-backdrop lg:hidden" role="dialog" aria-modal="true" aria-label={de ? "Zeitachse & Schnellsprung" : "Timeline & Quick Jumps"}>
          <button
            type="button"
            className="klar-conv-sheet-scrim"
            aria-label={de ? "Schließen" : "Close"}
            onClick={() => onOpenChange(false)}
          />
          <div className="klar-conv-sheet-panel">
            <div className="klar-conv-sheet-head">
              <div className="flex items-center gap-2">
                <ListTreeIcon className="size-4 text-primary" aria-hidden="true" />
                <span className="font-semibold text-sm">{de ? "Gesprächs-Zeitachse" : "Conversation Timeline"}</span>
              </div>
              <button
                type="button"
                className="klar-conv-sheet-close"
                onClick={() => onOpenChange(false)}
                aria-label={de ? "Schließen" : "Close"}
              >
                <XIcon className="size-4" aria-hidden="true" />
              </button>
            </div>
            <CondensedTimelineRail
              groups={groups}
              totalCount={totalCount}
              visibleCount={visibleCount}
              activeKey={activeKey}
              locale={locale}
              compact
              onJumpToItem={(idx, key) => {
                onOpenChange(false);
                onJumpToItem(idx, key);
              }}
              onJumpTop={() => {
                onOpenChange(false);
                onJumpTop();
              }}
            />
          </div>
        </div>
      ) : null}
    </>
  );
}
