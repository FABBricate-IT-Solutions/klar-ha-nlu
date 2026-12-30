import { useEffect, type RefObject } from "react";

const ACTIVE_SELECTOR = 'button.active, button.is-active, [data-active], [aria-current="page"], [aria-selected="true"]';

function syncOverflowAttrs(el: HTMLElement) {
  const maxScroll = el.scrollWidth - el.clientWidth;
  const hasOverflow = maxScroll > 2;
  const left = hasOverflow && el.scrollLeft > 2;
  const right = hasOverflow && el.scrollLeft < maxScroll - 2;
  if (left) el.dataset.overflowLeft = "true";
  else delete el.dataset.overflowLeft;
  if (right) el.dataset.overflowRight = "true";
  else delete el.dataset.overflowRight;
}

function centerActiveTab(el: HTMLElement) {
  if (el.scrollWidth <= el.clientWidth + 2) return;
  const active = el.querySelector<HTMLElement>(ACTIVE_SELECTOR);
  if (!active || typeof active.scrollIntoView !== "function") return;
  active.scrollIntoView({ behavior: "smooth", inline: "center", block: "nearest" });
}

/**
 * Keeps a single-row tab rail horizontally scrollable on narrow screens with dynamic
 * edge-fade affordances (`data-overflow-left` / `data-overflow-right`) and smooth
 * auto-centering of the active tab.
 */
export function useScrollableTabRail<T extends HTMLElement>(ref: RefObject<T | null>, activeKey?: string) {
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const update = () => syncOverflowAttrs(el);
    update();

    el.addEventListener("scroll", update, { passive: true });
    window.addEventListener("resize", update, { passive: true });

    let ro: ResizeObserver | null = null;
    if (typeof ResizeObserver !== "undefined") {
      ro = new ResizeObserver(update);
      ro.observe(el);
    }

    let mo: MutationObserver | null = null;
    if (typeof MutationObserver !== "undefined") {
      mo = new MutationObserver(() => {
        centerActiveTab(el);
        update();
      });
      mo.observe(el, { subtree: true, attributes: true, attributeFilter: ["data-active", "class", "aria-current", "aria-selected"] });
    }

    return () => {
      el.removeEventListener("scroll", update);
      window.removeEventListener("resize", update);
      ro?.disconnect();
      mo?.disconnect();
    };
  }, [ref]);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    centerActiveTab(el);
    syncOverflowAttrs(el);
  }, [ref, activeKey]);
}
