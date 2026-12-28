import { ActivityIcon, CheckCircle2Icon, CpuIcon, GaugeIcon } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
  live,
  canApply,
  onApply,
  onReplay,
  onOpenCalibrate,
}: {
  view: DashboardData;
  t: Messages;
  locale: Locale;
  activeLang: string;
  samples: string[];
  totalTurns: number;
  live?: boolean;
  canApply: boolean;
  onApply: () => void;
  onReplay: (text: string) => void;
  onOpenCalibrate: () => void;
}) {
  const tCopy = telemetryCopy(locale);
  const results = view.results;
  const llm = view.llm;

  const autonomyRate = results?.total
    ? results.nlu_autonomy_rate ?? ((results.decision_mix.execute + results.decision_mix.confirm) / results.total)
    : 1;
  const readinessPct = view.counts.assist > 0 ? Math.round((view.counts.high / view.counts.assist) * 100) : 100;
  const repeats = results?.repeats_within_30s ?? 0;
  const latency = results?.latency_us;
  const hasLatency = Boolean(latency && latency.samples > 0);

  return (
    <>
      <section className="klar-hero-stage mb-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex flex-col gap-2 min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant="outline" className="w-fit gap-1.5">
                <span className="live-dot" aria-hidden="true" />
                {t.engineReady}
              </Badge>
              {live ? <span className="chip">{tCopy.heroLiveSignal}</span> : null}
              <span className="chip">{llm && llm.calls > 0 ? tCopy.heroVoiceLlm : tCopy.heroPureNlu}</span>
            </div>
            <h1>{t.understandsHome}</h1>
            <p className="muted m-0">
              {view.counts.assist} {t.assistVisible} · {view.counts.rooms} {t.rooms} · {view.counts.leftover} {t.open}
            </p>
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
          <div className="klar-kpi-sub">{tCopy.kpiAutonomySub}</div>
        </div>

        <button type="button" className="klar-kpi-card is-brand text-start" onClick={onOpenCalibrate}>
          <div className="flex items-center justify-between gap-2 w-full">
            <span className="klar-kpi-label">{tCopy.kpiReadiness}</span>
            <CheckCircle2Icon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <div className="klar-kpi-value">{readinessPct}%</div>
          <div className="klar-kpi-sub">
            {view.counts.high} · {tCopy.kpiReadinessSub.replace("{total}", String(view.counts.assist))}
          </div>
        </button>

        <div className={`klar-kpi-card ${repeats > 0 ? "is-medium" : "is-cyan"}`}>
          <div className="flex items-center justify-between gap-2">
            <span className="klar-kpi-label">{tCopy.kpiThroughput}</span>
            <ActivityIcon className="size-4 text-muted-foreground" aria-hidden="true" />
          </div>
          <div className="klar-kpi-value">{totalTurns}</div>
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
