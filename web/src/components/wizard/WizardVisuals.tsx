import {
  BellIcon,
  BotIcon,
  CheckCircle2Icon,
  CpuIcon,
  GlobeIcon,
  HomeIcon,
  MessageSquareQuoteIcon,
  MoonIcon,
  ShieldCheckIcon,
  SparklesIcon,
  SunIcon,
  ThermometerIcon,
  Volume2Icon,
  ZapIcon,
} from "lucide-react";
import type { Locale, Mode, Theme } from "../../types";

export function ChromeHeroPreview({
  theme,
  locale,
  allAssist,
  selectedCount,
}: {
  theme: Theme;
  locale: Locale;
  allAssist: boolean;
  selectedCount: number;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const isLight = theme === "light";
  return (
    <div className="wizard-hero-card">
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <div className="flex items-center gap-2.5 min-w-0">
          <span className="wizard-hero-icon is-brand">
            {isLight ? <SunIcon className="size-4" /> : <MoonIcon className="size-4" />}
          </span>
          <div className="min-w-0">
            <div className="text-xs font-semibold text-foreground">
              {de ? "Live-Vorschau deiner Konsole" : "Live console preview"}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {isLight
                ? de ? "Helles Tages-Design · Sand & Koralle" : "Light daylight theme · Warm sand & coral"
                : de ? "Dunkles Studio-Design · Obsidian & Koralle" : "Dark studio theme · Obsidian & coral"}
            </div>
          </div>
        </div>
        <span className="wizard-hero-pill">
          <GlobeIcon className="size-3" />
          {locale.toUpperCase()} · {allAssist ? (de ? "67 Assist-Sprachen" : "67 Assist packs") : `${selectedCount} ${de ? "gepinnt" : "pinned"}`}
        </span>
      </div>

      {/* Miniature live console swatch */}
      <div
        className="mt-2.5 rounded-lg border p-2.5 flex items-center justify-between gap-3 transition-colors"
        style={{
          background: isLight ? "#faf6f0" : "#121316",
          borderColor: isLight ? "#e5ddd1" : "#262830",
          color: isLight ? "#1b1c20" : "#eef0f4",
        }}
      >
        <div className="flex items-center gap-2">
          <span className="size-2.5 rounded-full" style={{ background: "#eb6f3f" }} />
          <span className="text-[11px] font-semibold">Klar!</span>
          <span
            className="rounded-full px-2 py-0.5 text-[10px] font-medium"
            style={{
              background: isLight ? "rgba(235,111,63,0.14)" : "rgba(235,111,63,0.2)",
              color: "#eb6f3f",
            }}
          >
            Home
          </span>
          <span className="text-[10px] opacity-55">Stimme</span>
          <span className="text-[10px] opacity-55">Haus</span>
        </div>
        <span
          className="mono text-[10px] rounded px-1.5 py-0.5"
          style={{
            background: isLight ? "rgba(20,184,166,0.14)" : "rgba(34,211,238,0.14)",
            color: isLight ? "#0f766e" : "#22d3ee",
          }}
        >
          &lt; 2 ms NLU
        </span>
      </div>
    </div>
  );
}

export function UnitsHeroPreview({
  unit,
  locale,
}: {
  unit: "metric" | "imperial";
  locale: string;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const isMetric = unit === "metric";
  return (
    <div className="wizard-hero-card">
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="flex items-center gap-3 rounded-lg border border-border/60 bg-background/60 p-2.5">
          <span className="wizard-hero-icon is-brand">
            <ThermometerIcon className="size-4" />
          </span>
          <div className="min-w-0">
            <div className="mono text-base font-bold leading-tight text-foreground">
              {isMetric ? "21.5 °C" : "71 °F"}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {isMetric
                ? de ? "„Heizung auf 21 Grad“" : "“Set heat to 21 degrees”"
                : de ? "„Heizung auf 71 Grad“" : "“Set heat to 71 degrees”"}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-3 rounded-lg border border-border/60 bg-background/60 p-2.5">
          <span className="wizard-hero-icon is-ok">
            <ShieldCheckIcon className="size-4" />
          </span>
          <div className="min-w-0">
            <div className="text-xs font-semibold text-foreground">
              {de ? "Präzise Einheiten" : "Exact unit parsing"}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {de ? "Prozent, Timer & Licht bleiben unverändert" : "Percent, timers & lights stay untouched"}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

export function LlmPipelinePreview({
  connected,
  modelName,
  locale,
}: {
  connected: boolean;
  modelName?: string;
  locale: string;
}) {
  const de = locale.toLowerCase().startsWith("de");
  return (
    <div className="wizard-hero-card">
      <div className="flex flex-wrap items-center justify-between gap-2 mb-2.5">
        <span className="text-xs font-semibold text-foreground">
          {de ? "So arbeitet Klar's Dual-Engine" : "How Klar's Dual-Engine works"}
        </span>
        <span className={`wizard-hero-pill ${connected ? "is-ok" : ""}`}>
          {connected ? (
            <>
              <SparklesIcon className="size-3" />
              {modelName || "LLM aktiv"}
            </>
          ) : (
            <>
              <CpuIcon className="size-3" />
              {de ? "100 % Offline NLU-Only" : "100% Offline NLU-Only"}
            </>
          )}
        </span>
      </div>
      <div className="wizard-pipeline-flow">
        <div className="wizard-pipe-node is-active">
          <ZapIcon className="size-3.5 text-emerald-400 shrink-0" />
          <div>
            <div className="text-[11px] font-semibold leading-tight">Rust NLU</div>
            <div className="mono text-[10px] text-muted-foreground">&lt; 2 ms · lokal</div>
          </div>
        </div>
        <span className="wizard-pipe-arrow" aria-hidden="true">→</span>
        <div className="wizard-pipe-node">
          <HomeIcon className="size-3.5 text-primary shrink-0" />
          <div>
            <div className="text-[11px] font-semibold leading-tight">Home Assistant</div>
            <div className="text-[10px] text-muted-foreground">{de ? "Direkt schalten" : "Direct execute"}</div>
          </div>
        </div>
        <span className="wizard-pipe-arrow" aria-hidden="true">+</span>
        <div className={`wizard-pipe-node ${connected ? "is-cyan" : "is-muted"}`}>
          <BotIcon className="size-3.5 text-cyan-300 shrink-0" />
          <div>
            <div className="text-[11px] font-semibold leading-tight">Fast Voice-LLM</div>
            <div className="text-[10px] text-muted-foreground">
              {connected ? (de ? "Chat, Refine & Lotse" : "Chat, Refine & Lotse") : (de ? "Optional" : "Optional")}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

const SAMPLE_REPLIES_DE: Record<string, string> = {
  default: "Licht im Wohnzimmer ist an.",
  butler: "Sehr wohl — ich habe die Beleuchtung im Wohnzimmer eingeschaltet.",
  jarvis: "Wohnzimmerbeleuchtung aktiviert, Sir. Alle Systeme nominal.",
  locker: "Klar, das Wohnzimmerlicht ist an!",
  pirat: "Aye! Die Kajütenlampen im Wohnzimmer leuchten, Käpt'n!",
  sarkastisch: "Wohnzimmerlicht ist an. Endlich wieder sehen, was passiert.",
  grantig: "Licht im Wohnzimmer ist an. Zufrieden?",
  party: "Wooo! Licht im Wohnzimmer an — die Stimmung steigt!",
  hippie: "Friede und warmes Licht fürs Wohnzimmer, ganz entspannt.",
  gollum: "Mein Schatz… das Licht im Wohnzimmer leuchtet jetzt, ja!",
  fuersorglich: "Ich habe dir das Licht im Wohnzimmer angemacht — mach es dir gemütlich.",
  custom: "Deine individuelle Klar!-Stimme antwortet genau in deinem eigenen Stil.",
};

const SAMPLE_REPLIES_EN: Record<string, string> = {
  default: "Living room light is on.",
  butler: "Very good — I have illuminated the living room for you.",
  jarvis: "Living room illumination online, Sir. All systems nominal.",
  locker: "Sure thing, living room light is on!",
  pirat: "Aye! The living room lanterns are blazing bright, Captain!",
  sarkastisch: "Living room light is on. Truly groundbreaking stuff.",
  grantig: "Living room light's on. Happy now?",
  party: "Let's go! Living room lights are up — time to shine!",
  hippie: "Bringing warm groovy light into the living room, peace.",
  gollum: "Precious… the living room light glows now, yesss!",
  fuersorglich: "I turned the living room light on for you — hope you're comfy.",
  custom: "Your custom Klar! voice replies in your very own style.",
};

export function VoicePersonalityPreview({
  personality,
  refineOn,
  locale,
}: {
  personality: string;
  refineOn: boolean;
  locale: string;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const sample = (de ? SAMPLE_REPLIES_DE : SAMPLE_REPLIES_EN)[personality] || (de ? SAMPLE_REPLIES_DE.default : SAMPLE_REPLIES_EN.default);

  return (
    <div className="wizard-hero-card">
      <div className="flex items-center justify-between gap-2 mb-2">
        <div className="flex items-center gap-2">
          <span className="wizard-hero-icon is-brand">
            <MessageSquareQuoteIcon className="size-4" />
          </span>
          <div>
            <div className="text-xs font-semibold text-foreground">
              {de ? "Live-Antwort-Vorschau" : "Live reply preview"}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {de ? "„Mach das Licht im Wohnzimmer an“" : "“Turn on the living room light”"}
            </div>
          </div>
        </div>
        <div className="wizard-eq-bars" aria-hidden="true">
          <span />
          <span />
          <span />
          <span />
        </div>
      </div>
      <div className="rounded-lg border border-primary/30 bg-primary/8 px-3 py-2 text-xs text-foreground leading-relaxed">
        “{sample}”
      </div>
      <div className="mt-2 flex items-center justify-between text-[11px] text-muted-foreground">
        <span>{de ? `Stil: ${personality}` : `Style: ${personality}`}</span>
        <span>{refineOn ? (de ? "✨ Sprach-Feinschliff aktiv" : "✨ Speech refine active") : (de ? "⚡ Direkte NLU-Antwort" : "⚡ Instant NLU reply")}</span>
      </div>
    </div>
  );
}

export function HouseModePreview({
  mode,
  confirmRisky,
  quietAck,
  locale,
}: {
  mode: Mode;
  confirmRisky: boolean;
  quietAck: boolean;
  locale: string;
}) {
  const de = locale.toLowerCase().startsWith("de");
  return (
    <div className="wizard-hero-card">
      <div className="grid gap-2 sm:grid-cols-3 text-[11px]">
        <div className="flex items-center gap-2 rounded-lg border border-border/60 bg-background/60 p-2">
          <HomeIcon className="size-3.5 text-primary shrink-0" />
          <div className="min-w-0">
            <div className="font-semibold text-foreground truncate">
              {mode === "full" ? (de ? "Vollmodus" : "Full control") : (de ? "Nur Räume" : "Rooms only")}
            </div>
            <div className="text-[10px] text-muted-foreground truncate">
              {mode === "full" ? (de ? "Schaltet Geräte" : "Resolves devices") : (de ? "Nur Kontext" : "Context only")}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2 rounded-lg border border-border/60 bg-background/60 p-2">
          <ShieldCheckIcon className={`size-3.5 shrink-0 ${confirmRisky ? "text-emerald-400" : "text-amber-400"}`} />
          <div className="min-w-0">
            <div className="font-semibold text-foreground truncate">
              {confirmRisky ? (de ? "Schutz aktiv" : "Guard on") : (de ? "Direkt" : "Direct")}
            </div>
            <div className="text-[10px] text-muted-foreground truncate">
              {de ? "Schlösser & Tore" : "Locks & covers"}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2 rounded-lg border border-border/60 bg-background/60 p-2">
          {quietAck ? <BellIcon className="size-3.5 text-cyan-300 shrink-0" /> : <Volume2Icon className="size-3.5 text-cyan-300 shrink-0" />}
          <div className="min-w-0">
            <div className="font-semibold text-foreground truncate">
              {quietAck ? (de ? "Leiser Ton" : "Quiet chime") : (de ? "Sprachantwort" : "Spoken reply")}
            </div>
            <div className="text-[10px] text-muted-foreground truncate">
              {de ? "Licht an / aus" : "Light on / off"}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

export function LaunchReadinessHero({
  locale,
  leftover,
  llmReady,
}: {
  locale: string;
  leftover: number;
  llmReady: boolean;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const checks = [
    de ? "Deterministische Rust-NLU (< 2 ms)" : "Deterministic Rust NLU (< 2 ms)",
    llmReady ? (de ? "Fast Voice-LLM & Lotse KI bereit" : "Fast Voice-LLM & Lotse AI ready") : (de ? "100 % Offline NLU-Modus" : "100% Offline NLU mode"),
    de ? "Klar Voice & Wyoming :10541 konfiguriert" : "Klar Voice & Wyoming :10541 configured",
    leftover > 0
      ? de ? `${leftover} offene Geräte für Haus → Zuordnung` : `${leftover} open devices for House → Mapping`
      : de ? "Alle Haus-Geräte sauber zugeordnet" : "All home devices mapped cleanly",
  ];
  return (
    <div className="wizard-hero-card is-launch">
      <div className="flex items-center gap-2.5 mb-2.5">
        <span className="wizard-hero-icon is-ok">
          <SparklesIcon className="size-4" />
        </span>
        <div>
          <div className="text-sm font-semibold text-foreground">
            {de ? "Dein Klar! Setup ist startklar" : "Your Klar! setup is ready to launch"}
          </div>
          <div className="text-[11px] text-muted-foreground">
            {de ? "Alle Einstellungen werden sicher lokal auf deiner Engine gespeichert." : "Everything is stored locally on your Klar engine."}
          </div>
        </div>
      </div>
      <div className="grid gap-1.5 sm:grid-cols-2">
        {checks.map((item) => (
          <div key={item} className="flex items-center gap-1.5 text-[11px] text-foreground/90">
            <CheckCircle2Icon className="size-3.5 text-emerald-400 shrink-0" />
            <span className="truncate">{item}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
