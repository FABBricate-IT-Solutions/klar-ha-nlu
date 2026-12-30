import { ActivityIcon, CheckCircle2Icon, CpuIcon, GaugeIcon, HomeIcon, MicIcon } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { VoiceHealthSummary } from "../../api";
import type { Messages } from "../../i18n";
import type { Dashboard as DashboardData, Locale } from "../../types";
import { HeroQuickTest } from "./HeroQuickTest";
import { formatLatencyUs, formatPct, telemetryCopy } from "./telemetryCopy";

export function DashboardHero({
  view,
  t,
  locale,
  activeLang,
  samples,
  totalTurns,
  openCount,
  live,
  canApply,
  voiceHealth,
  onApply,
  onReplay,
  onOpenCalibrate,
  onOpenVoice,
}: {
  view: DashboardData;
  t: Messages;
  locale: Locale;
  activeLang: string;
  samples: string[];
  totalTurns: number;
  openCount: number;
  live?: boolean;
  canApply: boolean;
  voiceHealth?: VoiceHealthSummary | null;
  onApply: () => void;
  onReplay: (text: string) => void;
  onOpenCalibrate: () => void;
  onOpenVoice?: () => void;
}) {
  const tCopy = telemetryCopy(locale);
  const results = view.results;
  const llm = view.llm;

  const autonomyRate = results?.total
    ? results.nlu_autonomy_rate ?? ((results.decision_mix.execute + results.decision_mix.confirm) / results.total)
    : 1;
  const autonomyPct = Math.round(Math.max(0, Math.min(1, autonomyRate)) * 100);
  const readinessPct = view.counts.assist > 0 ? Math.round((view.counts.high / view.counts.assist) * 100) : 100;
  const repeats = results?.repeats_within_30s ?? 0;
  const latency = results?.latency_us;
  const hasLatency = Boolean(latency && latency.samples > 0);
  const sparkDays = view.traffic.by_day.slice(-7);
  const sparkMax = Math.max(1, ...sparkDays.map((d) => d.count));

  return (
    <>
      <section className="klar-hero-stage mb-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex flex-col gap-1.5 min-w-0">
            <div className="flex flex-wrap items-center gap-2.5">
              <span className="klar-voice-badge-icon" aria-hidden="true">
                <HomeIcon className="size-4" />
              </span>
              <h1 className="m-0">{t.understandsHome}</h1>
            </div>
            <div className="flex flex-wrap items-center gap-2 pt-0.5">
              <Badge variant="outline" className="w-fit gap-1.5">
                <span className="live-dot" aria-hidden="true" />
                {t.engineReady}
              </Badge>
              {live ? <span className="chip">{tCopy.heroLiveSignal}</span> : null}
              {voiceHealth && onOpenVoice ? (
                <button
                  type="button"
                  onClick={onOpenVoice}
                  className="chip inline-flex items-center gap-1.5 cursor-pointer hover:border-primary/60 transition"
                >
                  <span
                    className={`size-1.5 rounded-full ${voiceHealth.wyoming_stt_up ? "bg-emerald-500" : "bg-rose-500"}`}
                    aria-hidden="true"
                  />
                  <MicIcon className="size-3" aria-hidden="true" />
                  <span>Klar Voice</span>
                  {voiceHealth.voxlock_loaded ? <span className="text-primary">· VoxLock</span> : null}
                </button>
              ) : null}
              <span className="chip">{llm && llm.calls > 0 ? tCopy.heroVoiceLlm : tCopy.heroPureNlu}</span>
              <span className="muted text-xs">
                {view.counts.assist} {t.assistVisible} · {view.counts.rooms} {t.rooms}
                {openCount > 0 ? ` · ${openCount} ${t.open}` : ""}
              </span>
            </div>
          </div>
          {canApply ? <Button type="button" onClick={onApply}>{t.applyAll}</Button> : null}
        </div>

        <HeroQuickTest
          locale={locale}
          parseLanguage={activeLang}
          samples={samples}
          onReplay={onReplay}
        />
      </section>

      <section className="klar-kpi-strip mb-5">
        <div className="klar-kpi-card is-high">
          <div className="flex items-center justify-between gap-2">
            <span className="klar-kpi-label">{tCopy.kpiAutonomy}</span>
            <CpuIcon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <div className="klar-kpi-value">{formatPct(autonomyRate)}</div>
          <div className="klar-kpi-meter" aria-hidden="true">
            <span className="is-high" style={{ width: `${autonomyPct}%` }} />
          </div>
          <div className="klar-kpi-sub">{tCopy.kpiAutonomySub}</div>
        </div>

        <button type="button" className="klar-kpi-card is-brand text-start" onClick={onOpenCalibrate}>
          <div className="flex items-center justify-between gap-2 w-full">
            <span className="klar-kpi-label">{tCopy.kpiReadiness}</span>
            <CheckCircle2Icon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <div className="klar-kpi-value">{readinessPct}%</div>
          <div className="klar-kpi-meter" aria-hidden="true">
            <span className="is-brand" style={{ width: `${readinessPct}%` }} />
          </div>
          <div className="klar-kpi-sub">
            {view.counts.high} · {tCopy.kpiReadinessSub.replace("{total}", String(view.counts.assist))}
          </div>
        </button>

        <div className={`klar-kpi-card ${repeats > 0 ? "is-medium" : "is-cyan"}`}>
          <div className="flex items-center justify-between gap-2">
            <span className="klar-kpi-label">{tCopy.kpiThroughput}</span>
            <ActivityIcon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <div className="flex items-end justify-between gap-3">
            <div className="klar-kpi-value">{totalTurns}</div>
            {sparkDays.length > 1 ? (
              <div className="klar-kpi-spark" aria-hidden="true">
                {sparkDays.map((d) => (
                  <span key={d.day} style={{ height: `${Math.max(18, Math.round((d.count / sparkMax) * 100))}%` }} />
                ))}
              </div>
            ) : null}
          </div>
          <div className="klar-kpi-sub">
            {repeats > 0 ? tCopy.kpiRepeatsSub.replace("{n}", String(repeats)) : tCopy.kpiNoRepeats}
          </div>
        </div>

        <div className="klar-kpi-card is-cyan">
          <div className="flex items-center justify-between gap-2">
            <span className="klar-kpi-label">{tCopy.kpiSpeed}</span>
            <GaugeIcon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <div className="klar-kpi-value">
            {hasLatency && latency ? formatLatencyUs(latency.p50_us) : "< 1 ms"}
          </div>
          <div className="klar-kpi-meter" aria-hidden="true">
            <span className="is-cyan" style={{ width: hasLatency && latency ? `${Math.max(12, Math.min(100, 100 - Math.round(latency.p50_us / 100)))}%` : "96%" }} />
          </div>
          <div className="klar-kpi-sub">
            {hasLatency && latency
              ? tCopy.kpiSpeedSub.replace("{p90}", formatLatencyUs(latency.p90_us))
              : tCopy.kpiSpeedPure}
          </div>
        </div>
      </section>
    </>
  );
}
