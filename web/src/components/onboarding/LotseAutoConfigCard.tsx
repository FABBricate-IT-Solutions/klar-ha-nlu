import { CheckCircle2Icon, GaugeIcon, Loader2Icon, LockIcon, CpuIcon, SparklesIcon, ZapIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { api } from "../../api";
import type { AutoConfigureResult } from "../../types";

type ProfileId = "turbo" | "balanced" | "privacy_local" | "low_ram" | "benchmark_auto";

const PROFILES: Array<{
  id: ProfileId;
  titleDe: string;
  titleEn: string;
  descDe: string;
  descEn: string;
  badge: string;
}> = [
  {
    id: "turbo",
    titleDe: "Turbo (Schnellste Antwort)",
    titleEn: "Turbo (Lowest Latency)",
    descDe: "EOS 0,14 s · Streaming TTS · 256× LRU-Cache · schnellstes lokales Rust-LLM",
    descEn: "EOS 0.14s · streaming TTS · 256-entry LRU cache · fastest local Rust LLM",
    badge: "⚡",
  },
  {
    id: "balanced",
    titleDe: "Ausgewogen (Empfohlen)",
    titleEn: "Balanced (Recommended)",
    descDe: "EOS Schnell · 192× LRU-Cache · Status-Veredelung · Sicherheits-Rückfrage",
    descEn: "Fast EOS · 192-entry LRU cache · status refinement · risky confirm",
    badge: "✨",
  },
  {
    id: "privacy_local",
    titleDe: "100% Lokal & Privat",
    titleEn: "100% Local & Private",
    descDe: "Lokales ONNX STT + Lokales TTS + Eingebautes Rust-LLM — null Cloud",
    descEn: "Local ONNX STT + local TTS + built-in Rust LLM — zero cloud",
    badge: "🔒",
  },
  {
    id: "low_ram",
    titleDe: "Sparsam (Pi / Wenig RAM)",
    titleEn: "Low RAM (Pi / Light)",
    descDe: "ReDimNet Light · Whisper Base · 64× Cache (16 MB) · SmolLM2 360M",
    descEn: "ReDimNet Light · Whisper Base · 64-entry cache (16 MB) · SmolLM2 360M",
    badge: "🪶",
  },
  {
    id: "benchmark_auto",
    titleDe: "Auto-Benchmark & Anwenden",
    titleEn: "Auto-Benchmark & Apply",
    descDe: "Misst STT, TTS & LLM live auf CPU/GPU/NPU/Hybrid und aktiviert die Sieger",
    descEn: "Benchmarks STT, TTS & LLM live on CPU/GPU/NPU/Hybrid and applies winners",
    badge: "📊",
  },
];

export function LotseAutoConfigCard({
  locale = "de",
  compact = false,
  onApplied,
}: {
  locale?: string;
  compact?: boolean;
  onApplied?: (res: AutoConfigureResult) => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [selected, setSelected] = useState<ProfileId>("balanced");
  const [downloadMissing, setDownloadMissing] = useState(true);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<AutoConfigureResult | null>(null);

  const run = async (profileId: ProfileId = selected) => {
    setBusy(true);
    try {
      const res = await api.onboardingAutoConfigure({
        profile: profileId,
        download_missing: downloadMissing,
        run_benchmark: profileId === "benchmark_auto",
      });
      setResult(res);
      toast.success(
        de
          ? `Lotse hat Profil „${profileId}“ automatisch eingerichtet`
          : `Lotse automatically applied "${profileId}" profile`,
      );
      onApplied?.(res);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className={`flex flex-col gap-3 rounded-xl border border-primary/35 bg-gradient-to-br from-primary/10 via-background to-emerald-500/5 ${
        compact ? "p-3" : "p-4"
      }`}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5 text-sm font-semibold text-foreground">
            <SparklesIcon className="size-4 text-primary shrink-0" />
            {de ? "Automatische Einstellungen via Lotse" : "Automatic Configuration via Lotse"}
          </div>
          <p className="m-0 mt-0.5 text-[11px] text-muted-foreground">
            {de
              ? "Lotse analysiert deine Hardware (CPU/GPU/NPU) und stellt NLU, Klar Voice, Antwort-LRU-Cache und das lokale Rust-LLM optimal ein."
              : "Lotse inspects your hardware (CPU/GPU/NPU) and tunes NLU, Klar Voice, TTS LRU cache, and the built-in Rust LLM automatically."}
          </p>
        </div>
        <Badge variant="outline" className="mono text-[10.5px] border-primary/40 text-primary">
          1-Click Lotse
        </Badge>
      </div>

      <div className={`grid grid-cols-1 gap-2 ${compact ? "sm:grid-cols-2 lg:grid-cols-3" : "sm:grid-cols-2 lg:grid-cols-5"}`}>
        {PROFILES.map((p) => {
          const active = selected === p.id;
          return (
            <button
              key={p.id}
              type="button"
              disabled={busy}
              onClick={() => setSelected(p.id)}
              className={`flex flex-col items-start gap-1 rounded-lg border p-2.5 text-left transition ${
                active
                  ? "border-primary bg-primary/12 text-foreground"
                  : "border-border/60 bg-background/60 text-muted-foreground hover:border-border hover:text-foreground"
              }`}
            >
              <span className="flex items-center gap-1 text-xs font-semibold text-foreground">
                {p.id === "turbo" ? (
                  <ZapIcon className="size-3.5 text-amber-400" />
                ) : p.id === "privacy_local" ? (
                  <LockIcon className="size-3.5 text-emerald-400" />
                ) : p.id === "benchmark_auto" ? (
                  <GaugeIcon className="size-3.5 text-cyan-400" />
                ) : p.id === "low_ram" ? (
                  <CpuIcon className="size-3.5 text-violet-400" />
                ) : (
                  <SparklesIcon className="size-3.5 text-primary" />
                )}
                {de ? p.titleDe : p.titleEn}
              </span>
              <span className="text-[10.5px] leading-snug text-muted-foreground">{de ? p.descDe : p.descEn}</span>
            </button>
          );
        })}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 pt-0.5">
        <label className="m-0 inline-flex items-center gap-2 text-xs text-muted-foreground cursor-pointer">
          <Switch checked={downloadMissing} onCheckedChange={setDownloadMissing} />
          <span>
            {de
              ? "Fehlende empfohlene lokale Modelle im Hintergrund laden"
              : "Download missing recommended local models in background"}
          </span>
        </label>
        <Button type="button" size="sm" disabled={busy} onClick={() => void run(selected)}>
          {busy ? <Loader2Icon className="size-3.5 animate-spin" /> : <SparklesIcon className="size-3.5" />}
          {busy
            ? de
              ? "Lotse optimiert…"
              : "Lotse is optimizing…"
            : de
              ? "Jetzt automatisch einrichten"
              : "Auto-configure now"}
        </Button>
      </div>

      {result ? (
        <div className="flex flex-col gap-1 rounded-lg border border-emerald-500/35 bg-emerald-500/10 p-2.5 text-[11px]">
          <div className="flex items-center gap-1.5 font-semibold text-emerald-300">
            <CheckCircle2Icon className="size-3.5" />
            {de ? `Profil „${result.profile}“ übernommen` : `Applied "${result.profile}" profile`}
          </div>
          {result.applied.map((line) => (
            <span key={line} className="text-foreground/90">
              • {line}
            </span>
          ))}
          {result.queued_downloads.length > 0 ? (
            <span className="mono text-cyan-300">
              {de ? "Downloads gestartet:" : "Downloads queued:"} {result.queued_downloads.join(", ")}
            </span>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
