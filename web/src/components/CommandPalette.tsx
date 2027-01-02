import {
  ArrowRightIcon,
  CpuIcon,
  FlaskConicalIcon,
  HomeIcon,
  HouseIcon,
  MessageSquareIcon,
  MicIcon,
  MoonIcon,
  RadioIcon,
  SearchIcon,
  SettingsIcon,
  ShieldIcon,
  SparklesIcon,
  SunIcon,
  UsersIcon,
  WavesIcon,
  ZapIcon,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import { DecisionBadge } from "./DecisionBadge";
import { askLotse } from "./lotse/lotseAsk";
import { formatLatencyUs, telemetryCopy, totalTraceUs } from "./telemetry/telemetryCopy";
import type { Messages } from "../i18n";
import type { ParseResult, Tab, Theme, UiState } from "../types";

type NavTarget = {
  id: string;
  label: string;
  hint: string;
  keywords: string;
  icon: typeof HomeIcon;
  run: () => void;
};

export function CommandPalette({
  open,
  onClose,
  t,
  locale,
  parseLanguage,
  theme,
  onGo,
  onReplay,
  onToggleTheme,
  onOpenLotse,
}: {
  open: boolean;
  onClose: () => void;
  t: Messages;
  locale: string;
  parseLanguage: string;
  theme: Theme;
  onGo: (tab: Tab, extra?: Partial<Pick<UiState, "voice_view" | "house_view" | "rules_view" | "settings_view">>) => void;
  onReplay: (text: string) => void;
  onToggleTheme: () => void;
  onOpenLotse: () => void;
}) {
  const copy = telemetryCopy(locale);
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const [previewState, setPreviewState] = useState<{ query: string; result: ParseResult | null }>({
    query: "",
    result: null,
  });
  const [parsingQuery, setParsingQuery] = useState<string | null>(null);

  const navItems = useMemo<NavTarget[]>(() => [
    { id: "home", label: t.home, hint: "Dashboard, Klar Voice & Home Graph", keywords: "home dashboard metrics correlation voice overview", icon: HomeIcon, run: () => onGo("home") },
    { id: "voice-people", label: `${t.voice} · People`, hint: "Enrolled voiceprints & HA links", keywords: "voice people enroll speaker samples", icon: UsersIcon, run: () => onGo("voice", { voice_view: "people" }) },
    { id: "voice-satellites", label: `${t.voice} · Satellites`, hint: "Room satellites & access policies", keywords: "voice satellites rooms policy voxlock", icon: RadioIcon, run: () => onGo("voice", { voice_view: "satellites" }) },
    { id: "voice-sessions", label: `${t.conversations} · Audio`, hint: "Unified timeline, Waveform A/B & Replay Lab", keywords: "voice sessions waveform replay audio conversations", icon: WavesIcon, run: () => onGo("conversations") },
    { id: "voice-engine", label: `${t.settings} · Klar Voice`, hint: "ONNX models, STT & HA Bridge", keywords: "voice onnx models redimnet silero voxlock stt settings", icon: CpuIcon, run: () => onGo("settings", { settings_view: "klar_voice" }) },
    { id: "lab", label: `${t.settings} · ${t.lab}`, hint: "Live NLU inspector", keywords: "lab parse debug trace test", icon: FlaskConicalIcon, run: () => onGo("settings", { settings_view: "lab" }) },
    { id: "rules-policies", label: `${t.rules} · ${t.policies}`, hint: "Match, Lexicon & House", keywords: "rules policies match lexicon govern seed", icon: ShieldIcon, run: () => onGo("rules", { rules_view: "policies" }) },
    { id: "rules-routines", label: `${t.rules} · ${t.routines}`, hint: "Voice scripts", keywords: "routines scripts macros", icon: ShieldIcon, run: () => onGo("rules", { rules_view: "routines" }) },
    { id: "rules-sentences", label: `${t.rules} · ${t.sentences}`, hint: "Custom phrases", keywords: "sentences phrases custom", icon: ShieldIcon, run: () => onGo("rules", { rules_view: "sentences" }) },
    { id: "house-calibrate", label: `${t.house} · ${t.calibrate}`, hint: "Room assignment", keywords: "house calibrate rooms inbox leftover", icon: HouseIcon, run: () => onGo("house", { house_view: "calibrate" }) },
    { id: "house-entities", label: `${t.house} · ${t.entities}`, hint: "Devices & aliases", keywords: "entities devices aliases tags", icon: HouseIcon, run: () => onGo("house", { house_view: "entities" }) },
    { id: "conversations", label: t.conversations, hint: "Live voice journal", keywords: "conversations history journal log", icon: MessageSquareIcon, run: () => onGo("conversations") },
    { id: "settings-llm", label: `${t.settings} · LLM`, hint: "Fast voice endpoint", keywords: "settings llm endpoint model thinking", icon: SettingsIcon, run: () => onGo("settings", { settings_view: "llm" }) },
    { id: "settings-voice", label: `${t.settings} · ${t.voice}`, hint: "Personality & refine", keywords: "voice personality refine speech", icon: SettingsIcon, run: () => onGo("settings", { settings_view: "voice" }) },
    { id: "settings-access", label: `${t.settings} · RBAC / Access`, hint: "Roles, groups & permissions", keywords: "rbac roles groups permissions access users security", icon: ShieldIcon, run: () => onGo("settings", { settings_view: "access" }) },
    { id: "settings-engine", label: `${t.settings} · Engine`, hint: "NLU modes & safety", keywords: "engine nlu rag safety confirm", icon: CpuIcon, run: () => onGo("settings", { settings_view: "engine" }) },
    { id: "action-lotse", label: copy.quickOpenLotse, hint: "Alt+L", keywords: "lotse trainer assistant ai", icon: SparklesIcon, run: onOpenLotse },
    { id: "action-theme", label: copy.quickToggleTheme, hint: theme === "light" ? "Dark" : "Light", keywords: "theme dark light mode", icon: theme === "light" ? MoonIcon : SunIcon, run: onToggleTheme },
  ], [t, copy.quickOpenLotse, copy.quickToggleTheme, theme, onGo, onOpenLotse, onToggleTheme]);

  const trimmed = query.trim();
  const preview = trimmed.length >= 3 && previewState.query === trimmed ? previewState.result : null;
  const parsing = trimmed.length >= 3 && (parsingQuery === trimmed || previewState.query !== trimmed);
  const filtered = useMemo(() => {
    if (!trimmed) return navItems.slice(0, 8);
    const needle = trimmed.toLowerCase();
    return navItems.filter(
      (item) =>
        item.label.toLowerCase().includes(needle)
        || item.hint.toLowerCase().includes(needle)
        || item.keywords.includes(needle),
    );
  }, [navItems, trimmed]);

  useEffect(() => {
    if (!open) return;
    const focusTimer = window.setTimeout(() => inputRef.current?.focus(), 10);
    const onEscape = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onEscape);
    return () => {
      window.clearTimeout(focusTimer);
      window.removeEventListener("keydown", onEscape);
    };
  }, [open, onClose]);

  useEffect(() => {
    if (!open || trimmed.length < 3) return;
    let alive = true;
    const timer = window.setTimeout(() => {
      if (!alive) return;
      setParsingQuery(trimmed);
      api.parse(trimmed, parseLanguage || locale || "en")
        .then((out) => {
          if (alive) setPreviewState({ query: trimmed, result: out });
        })
        .catch(() => {
          if (alive) setPreviewState({ query: trimmed, result: null });
        })
        .finally(() => {
          if (alive) setParsingQuery((current) => (current === trimmed ? null : current));
        });
    }, 220);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [open, trimmed, parseLanguage, locale]);

  if (!open) return null;

  const safeIndex = Math.min(activeIndex, Math.max(0, filtered.length - 1));
  const primaryIntent = preview?.plan?.steps?.[0]?.intent ?? preview?.candidates?.[0]?.plan?.steps?.[0]?.intent;
  const parseUs = totalTraceUs(preview?.trace?.stages);

  const runSelected = () => {
    const picked = filtered[safeIndex];
    if (picked) {
      picked.run();
      onClose();
      return;
    }
    if (trimmed) {
      onReplay(trimmed);
      onClose();
    }
  };

  return (
    <div
      className="klar-cmd-backdrop"
      role="presentation"
      onClick={(ev) => {
        if (ev.target === ev.currentTarget) onClose();
      }}
    >
      <section
        className="klar-cmd-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={copy.quickTrigger}
      >
        <div className="klar-cmd-input-row">
          <SearchIcon className="size-4 text-muted-foreground shrink-0" />
          <input
            ref={inputRef}
            className="klar-cmd-input"
            value={query}
            onChange={(ev) => {
              setQuery(ev.target.value);
              setActiveIndex(0);
            }}
            onKeyDown={(ev) => {
              if (ev.key === "ArrowDown") {
                ev.preventDefault();
                setActiveIndex((prev) => (filtered.length ? (prev + 1) % filtered.length : 0));
              } else if (ev.key === "ArrowUp") {
                ev.preventDefault();
                setActiveIndex((prev) => (filtered.length ? (prev - 1 + filtered.length) % filtered.length : 0));
              } else if (ev.key === "Enter") {
                ev.preventDefault();
                runSelected();
              }
            }}
            placeholder={copy.quickPlaceholder}
            aria-label={copy.quickTrigger}
          />
          <kbd className="lotse-kbd">Esc</kbd>
        </div>

        {trimmed.length >= 3 ? (
          <div className="klar-cmd-live">
            <div className="flex items-center justify-between gap-2">
              <span className="klar-kicker flex items-center gap-1.5">
                <ZapIcon className="size-3.5 text-primary" />
                {copy.quickLiveTitle}
              </span>
              {parsing ? (
                <span className="text-xs text-muted-foreground">{copy.quickParsing}</span>
              ) : preview ? (
                <div className="flex items-center gap-2">
                  <DecisionBadge decision={preview.decision.type} />
                  <span className="mono text-[11px]">{formatLatencyUs(parseUs)}</span>
                </div>
              ) : null}
            </div>

            {preview ? (
              <div className="mt-2 flex flex-col gap-2">
                {preview.speech ? <p className="text-sm font-medium m-0">{preview.speech}</p> : null}
                <div className="flex flex-wrap items-center gap-1.5">
                  {primaryIntent ? <span className="chip intent">{primaryIntent.name}</span> : null}
                  {primaryIntent?.slots?.slice(0, 4).map((slot) => (
                    <span className="slot-chip chip" key={`${slot.name}-${slot.value}`}>
                      {slot.name}={slot.value}
                    </span>
                  ))}
                  {preview.policy_trace?.match?.id ? (
                    <span className="chip">{preview.policy_trace.match.id}</span>
                  ) : null}
                </div>
                <div className="flex flex-wrap gap-2 pt-1">
                  <button
                    type="button"
                    className="klar-mini-btn is-primary"
                    onClick={() => {
                      onReplay(trimmed);
                      onClose();
                    }}
                  >
                    <FlaskConicalIcon className="size-3.5" />
                    {copy.quickOpenLab}
                  </button>
                  <button
                    type="button"
                    className="klar-mini-btn"
                    onClick={() => {
                      askLotse(`"${trimmed}" → ${preview.decision.type}${preview.speech ? ` (${preview.speech})` : ""}`);
                      onClose();
                    }}
                  >
                    <SparklesIcon className="size-3.5" />
                    {copy.quickAskLotse}
                  </button>
                </div>
              </div>
            ) : null}
          </div>
        ) : null}

        <div className="klar-cmd-list" role="listbox" aria-label={copy.quickNavTitle}>
          {filtered.length === 0 ? (
            <p className="px-3 py-4 text-xs text-muted-foreground m-0">{copy.quickNoMatches}</p>
          ) : (
            filtered.map((item, idx) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="option"
                  aria-selected={idx === safeIndex}
                  className={`klar-cmd-item${idx === safeIndex ? " is-active" : ""}`}
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => {
                    item.run();
                    onClose();
                  }}
                >
                  <span className="flex items-center gap-2.5 min-w-0">
                    <Icon className="size-4 text-muted-foreground shrink-0" />
                    <span className="truncate font-medium">{item.label}</span>
                  </span>
                  <span className="flex items-center gap-2 shrink-0 text-xs text-muted-foreground">
                    <span>{item.hint}</span>
                    <ArrowRightIcon className="size-3.5 opacity-60" />
                  </span>
                </button>
              );
            })
          )}
        </div>

        <div className="klar-cmd-foot">
          <span>{copy.quickHint}</span>
        </div>
      </section>
    </div>
  );
}
