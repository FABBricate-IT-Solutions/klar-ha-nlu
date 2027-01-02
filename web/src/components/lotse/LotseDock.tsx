import { SparklesIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { LOTSE_ASK_EVENT, LOTSE_PENDING_PROMPT_KEY } from "./lotseAsk";
import type { Messages } from "../../i18n";
import type { TrainerPageContext } from "../../types";

const LazyLotseDrawer = lazy(async () => {
  const mod = await import("./LotseDrawer");
  return { default: mod.LotseDrawer };
});

const MIN_W = 340;
const COMPACT_W = 460;
const WIDE_W = 640;
const STORE = "klar-lotse-width";

function clampWidth(px: number): number {
  const max = Math.max(MIN_W, Math.round(window.innerWidth * 0.92));
  return Math.min(max, Math.max(MIN_W, Math.round(px)));
}

function readWidth(): number {
  try {
    const raw = Number(window.localStorage.getItem(STORE));
    if (Number.isFinite(raw) && raw >= MIN_W) return clampWidth(raw);
  } catch {
    /* ignore */
  }
  return COMPACT_W;
}

export function LotseToggle({
  open,
  onOpenChange,
  t,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  t: Messages;
}) {
  return (
    <Button
      type="button"
      variant={open ? "default" : "outline"}
      size="sm"
      className="lotse-toggle-btn"
      title={`${t.trainer} (Alt+L)`}
      aria-pressed={open}
      aria-expanded={open}
      aria-controls="klar-trainer"
      onClick={() => onOpenChange(!open)}
    >
      <SparklesIcon data-icon="inline-start" />
      <span>{t.trainer}</span>
      <kbd className="lotse-kbd hidden sm:inline-flex">Alt+L</kbd>
    </Button>
  );
}

export function LotseDock({
  open,
  onOpenChange,
  t,
  language,
  pageContext,
  leftoverCount = 0,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  t: Messages;
  language?: string;
  pageContext?: TrainerPageContext;
  leftoverCount?: number;
}) {
  const [status, setStatus] = useState("");
  const [width, setWidth] = useState(readWidth);
  const [dragging, setDragging] = useState(false);
  const drag = useRef(false);

  useEffect(() => {
    document.documentElement.style.setProperty("--trainer-width", `${width}px`);
    try {
      window.localStorage.setItem(STORE, String(width));
    } catch {
      /* ignore */
    }
    return () => {
      document.documentElement.style.removeProperty("--trainer-width");
    };
  }, [width]);

  const [everOpened, setEverOpened] = useState(open);
  useEffect(() => {
    if (open) setEverOpened(true);
  }, [open]);
  const mounted = open || everOpened;

  // Global Alt+L toggle + Escape to close + open automatically on contextual "Ask Lotse".
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.altKey && !event.ctrlKey && !event.metaKey && event.key.toLowerCase() === "l") {
        event.preventDefault();
        if (!open) setEverOpened(true);
        onOpenChange(!open);
        return;
      }
      if (open && event.key === "Escape") {
        onOpenChange(false);
      }
    };
    const onAsk = (ev: Event) => {
      const prompt = (ev as CustomEvent<{ prompt?: string }>).detail?.prompt?.trim();
      if (prompt) {
        try {
          window.sessionStorage.setItem(LOTSE_PENDING_PROMPT_KEY, prompt);
        } catch {
          /* ignore */
        }
      }
      setEverOpened(true);
      if (!open) onOpenChange(true);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener(LOTSE_ASK_EVENT, onAsk);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener(LOTSE_ASK_EVENT, onAsk);
    };
  }, [open, onOpenChange]);

  const move = (clientX: number) => {
    const rtl = document.documentElement.dir === "rtl";
    setWidth(clampWidth(rtl ? clientX : window.innerWidth - clientX));
  };

  const wide = width >= 560;
  const toggleWide = () => setWidth(clampWidth(wide ? COMPACT_W : WIDE_W));

  return (
    <>
      {open ? (
        <button
          type="button"
          className="trainer-backdrop"
          aria-label={t.close}
          onClick={() => onOpenChange(false)}
        />
      ) : null}
      <aside
        className={`trainer-dock${dragging ? " is-resizing" : ""}`}
        id="klar-trainer"
        hidden={!open}
        inert={!open}
        aria-hidden={!open}
        aria-label={t.trainer}
      >
        <button
          type="button"
          className="trainer-resize"
          aria-label={t.trainer}
          onDoubleClick={toggleWide}
          onPointerDown={(event) => {
            drag.current = true;
            setDragging(true);
            event.currentTarget.setPointerCapture(event.pointerId);
          }}
          onPointerMove={(event) => {
            if (drag.current) move(event.clientX);
          }}
          onPointerUp={() => {
            drag.current = false;
            setDragging(false);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft") setWidth((prev) => clampWidth(prev + 24));
            if (event.key === "ArrowRight") setWidth((prev) => clampWidth(prev - 24));
          }}
        />
        {mounted ? (
          <Suspense fallback={null}>
            <LazyLotseDrawer
              t={t}
              language={language}
              pageContext={pageContext}
              leftoverCount={leftoverCount}
              active={open}
              wide={wide}
              onToggleWide={toggleWide}
              onClose={() => onOpenChange(false)}
              onStatus={setStatus}
            />
          </Suspense>
        ) : null}
        {status ? <p className="muted trainer-dock-status">{status}</p> : null}
      </aside>
    </>
  );
}
