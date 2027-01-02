import {
  ActivityIcon,
  CpuIcon,
  DatabaseIcon,
  HomeIcon,
  MicIcon,
  RadioIcon,
  RefreshCwIcon,
  SparklesIcon,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type EngineHealth } from "../api";
import { doctorCopy, fillDoctor } from "../doctorCopy";
import type { Messages } from "../i18n";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

function homeAge(locale: string, health: EngineHealth): string {
  const copy = doctorCopy(locale);
  const age = health.home.age_secs;
  if (age == null) return copy.ageNever;
  return fillDoctor(copy.age, { n: String(age) });
}

export function DoctorCard({ t, locale }: { t: Messages; locale: string }) {
  const de = locale.toLowerCase().startsWith("de");
  const copy = doctorCopy(locale);
  const [health, setHealth] = useState<EngineHealth | null>(null);
  const [error, setError] = useState(false);
  const [refreshing, setRefreshing] = useState(false);

  const load = useCallback((showSpin = false) => {
    if (showSpin) setRefreshing(true);
    api
      .health()
      .then((next) => {
        setHealth(next);
        setError(false);
      })
      .catch(() => {
        setHealth(null);
        setError(true);
      })
      .finally(() => {
        if (showSpin) setRefreshing(false);
      });
  }, []);

  useEffect(() => {
    let alive = true;
    void api
      .health()
      .then((next) => {
        if (!alive) return;
        setHealth(next);
        setError(false);
      })
      .catch(() => {
        if (!alive) return;
        setHealth(null);
        setError(true);
      });
    return () => {
      alive = false;
    };
  }, []);

  const reqs = health?.ops.requests ?? 0;
  const writes = health?.ops.overlay_writes ?? 0;
  const wyomingConns = health?.ops.wyoming_connects ?? 0;
  const opsMax = Math.max(1, reqs, writes, wyomingConns);

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <Card className="klar-surface-card">
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <CardTitle className="flex items-center gap-2">
                  <ActivityIcon className="size-4 text-primary" aria-hidden="true" />
                  {copy.title}
                </CardTitle>
                {health ? (
                  <Badge
                    variant="outline"
                    className={
                      health.ok
                        ? "gap-1.5 border-emerald-500/40 bg-emerald-500/10 text-emerald-400"
                        : "gap-1.5 border-rose-500/40 bg-rose-500/10 text-rose-400"
                    }
                  >
                    <span className={`size-2 rounded-full ${health.ok ? "bg-emerald-500 animate-pulse" : "bg-rose-500"}`} />
                    {health.ok ? t.engineReady : t.engineOffline}
                  </Badge>
                ) : null}
              </div>
              <CardDescription className="mt-1">{copy.hint}</CardDescription>
            </div>
            <Button type="button" variant="outline" size="sm" disabled={refreshing} onClick={() => load(true)}>
              <RefreshCwIcon className={`size-3.5 ${refreshing ? "animate-spin" : ""}`} />
              {de ? "Prüfen" : "Refresh"}
            </Button>
          </div>
        </CardHeader>

        <CardContent className="flex flex-col gap-4">
          {error ? (
            <p className="caption text-destructive">{copy.unavailable}</p>
          ) : !health ? (
            <p className="caption text-muted-foreground">{t.loading}</p>
          ) : (
            <>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                <DoctorTile
                  icon={<CpuIcon className="size-4" />}
                  label={copy.build}
                  ok={health.ok}
                  value={health.version}
                  detail={health.sha.slice(0, 12)}
                />
                <DoctorTile
                  icon={<HomeIcon className="size-4" />}
                  label={copy.home}
                  ok={health.home.entities > 0}
                  value={fillDoctor(copy.entities, { n: String(health.home.entities) })}
                  detail={`${health.home.source} · ${homeAge(locale, health)}`}
                />
                <DoctorTile
                  icon={<DatabaseIcon className="size-4" />}
                  label={copy.overlay}
                  ok={health.overlay.status === "ok" || health.overlay.status === "missing"}
                  value={health.overlay.status}
                  detail={de ? "Konfigurationsspeicher" : "Overlay store"}
                />
                <DoctorTile
                  icon={<SparklesIcon className="size-4" />}
                  label={copy.llm}
                  ok={health.llm.configured}
                  value={health.llm.configured ? t.llmConfigured : t.llmNotConfigured}
                  detail={[health.llm.provider, health.llm.model].filter(Boolean).join(" · ") || "—"}
                />
                <DoctorTile
                  icon={<RadioIcon className="size-4" />}
                  label={copy.wyoming}
                  ok={health.wyoming.listening}
                  value={health.wyoming.listening ? t.engineReady : t.engineOffline}
                  detail="Wyoming Intent"
                />
                {health.voice ? (
                  <DoctorTile
                    icon={<MicIcon className="size-4" />}
                    label="Klar Voice"
                    ok={health.voice.wyoming_stt_up}
                    value={health.voice.wyoming_stt_up ? (de ? "Aktiv" : "Active") : "Offline"}
                    detail={`${health.voice.enrolled_people} ${de ? "Stimmen" : "voices"} · ${health.voice.satellites} ${de ? "Satelliten" : "sats"}${health.voice.voxlock_loaded ? " · VoxLock v2" : ""}`}
                  />
                ) : null}
              </div>

              <div className="klar-doctor-ops">
                <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
                  <span className="klar-section-eyebrow">{copy.ops}</span>
                  <span className="mono text-[11px] text-muted-foreground">
                    req {reqs} · overlay {writes} · wyoming {wyomingConns}
                  </span>
                </div>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                  <OpsBar label={de ? "HTTP-Anfragen" : "HTTP requests"} value={reqs} max={opsMax} tone="is-cyan" />
                  <OpsBar label={de ? "Overlay-Writes" : "Overlay writes"} value={writes} max={opsMax} tone="is-brand" />
                  <OpsBar label={de ? "Wyoming-Verbindungen" : "Wyoming connects"} value={wyomingConns} max={opsMax} tone="is-high" />
                </div>
              </div>
            </>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

function DoctorTile({
  icon,
  label,
  ok,
  value,
  detail,
}: {
  icon: React.ReactNode;
  label: string;
  ok: boolean;
  value: string;
  detail: string;
}) {
  return (
    <section className={`klar-doctor-tile ${ok ? "is-ok" : "is-warn"}`}>
      <div className="flex items-center justify-between gap-2">
        <span className="inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
          <span className="text-primary">{icon}</span>
          <span>{label}</span>
        </span>
        <span className={`size-2 rounded-full ${ok ? "bg-emerald-500" : "bg-amber-400"}`} aria-hidden="true" />
      </div>
      <div className="text-base font-semibold tracking-tight text-foreground truncate">{value}</div>
      <div className="mono text-[11px] text-muted-foreground truncate">{detail}</div>
    </section>
  );
}

function OpsBar({ label, value, max, tone }: { label: string; value: number; max: number; tone: string }) {
  const pct = value > 0 ? Math.max(8, Math.round((value / max) * 100)) : 0;
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between text-xs">
        <span className="text-muted-foreground">{label}</span>
        <span className="mono font-semibold text-foreground">{value}</span>
      </div>
      <div className="klar-kpi-meter" aria-hidden="true">
        <span className={tone} style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
