import { ActivityIcon, FlameIcon, GaugeIcon, SparklesIcon } from "lucide-react";
import { useId, useMemo, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  LabelList,
  ReferenceArea,
  ReferenceLine,
  Scatter,
  ScatterChart,
  XAxis,
  YAxis,
  ZAxis,
} from "recharts";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";
import { askLotse } from "../lotse/lotseAsk";
import { formatLatencyUs, formatPct, telemetryCopy } from "./telemetryCopy";
import type { ConfidencePoint, CorrelationBucket, ResultWindow } from "../../types";

type Lens = "heatmap" | "scatter" | "rhythm";

const DECISION_COLOR: Record<string, string> = {
  execute: "var(--chart-1)",
  confirm: "var(--chart-2)",
  clarify: "var(--chart-3)",
  reject: "var(--chart-4)",
  error: "var(--chart-4)",
  chat: "var(--chart-5)",
};

function frictionTone(rate: number): "smooth" | "watch" | "hot" {
  if (rate >= 0.35) return "hot";
  if (rate >= 0.15) return "watch";
  return "smooth";
}

function CorrelationTile({
  row,
  kind,
  locale,
}: {
  row: CorrelationBucket;
  kind: "domain" | "area";
  locale: string;
}) {
  const copy = telemetryCopy(locale);
  const tone = frictionTone(row.friction_rate);
  const execPct = row.total > 0 ? Math.round(((row.execute + row.confirm) / row.total) * 100) : 0;
  const clarifyPct = row.total > 0 ? Math.round((row.clarify / row.total) * 100) : 0;
  const rejectPct = row.total > 0 ? Math.round((row.reject / row.total) * 100) : 0;
  const prompt = kind === "area"
    ? `Analysiere die Reibung im Raum "${row.key}": ${row.total} Turns, ${row.reject} Rejects, ${row.clarify} Clarifies, ${row.repeats} 30s-Wiederholungen.`
    : `Analysiere die Reibung bei Domain "${row.key}": ${row.total} Turns, ${row.reject} Rejects, ${row.clarify} Clarifies, ${row.repeats} 30s-Wiederholungen.`;

  return (
    <button
      type="button"
      className={`klar-corr-tile is-${tone}`}
      onClick={() => askLotse(prompt)}
      title={kind === "area" ? copy.askLotseArea : copy.askLotseDomain}
    >
      <div className="flex items-center justify-between gap-2 w-full">
        <span className="font-mono text-xs font-medium truncate">{row.key}</span>
        <span className={`klar-friction-pill is-${tone}`}>
          {row.friction_rate > 0 ? `${formatPct(row.friction_rate)} ${copy.frictionLabel}` : copy.smoothLabel}
        </span>
      </div>

      <div className="klar-stack-bar" aria-hidden="true">
        {execPct > 0 ? <span style={{ width: `${execPct}%`, background: "var(--high)" }} /> : null}
        {clarifyPct > 0 ? <span style={{ width: `${clarifyPct}%`, background: "var(--medium)" }} /> : null}
        {rejectPct > 0 ? <span style={{ width: `${rejectPct}%`, background: "var(--danger)" }} /> : null}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 text-[11px] text-muted-foreground w-full">
        <span>{row.total} {copy.turnsUnit} · {formatPct(row.avg_confidence)}</span>
        <span className="mono text-[11px]">{formatLatencyUs(row.avg_latency_us)}</span>
      </div>
      {row.repeats > 0 ? (
        <span className="text-[11px] text-primary flex items-center gap-1">
          <SparklesIcon className="size-3" />
          {row.repeats} {copy.repeatsUnit}
        </span>
      ) : null}
    </button>
  );
}

type ScatterDatum = {
  x: number;
  y: number;
  z: number;
  decision: string;
  matcher: string;
  domain: string;
  latencyUs: number;
};

export function CorrelationSuite({
  results,
  locale,
}: {
  results?: ResultWindow | null;
  locale: string;
}) {
  const uid = useId().replace(/:/g, "");
  const copy = telemetryCopy(locale);
  const [lens, setLens] = useState<Lens>("heatmap");

  const domains = results?.by_domain ?? [];
  const areas = results?.by_area ?? [];
  const scatterData = useMemo<ScatterDatum[]>(
    () =>
      (results?.confidence_points ?? []).map((pt: ConfidencePoint) => ({
        x: Math.round(pt.confidence * 100),
        y: Math.round(pt.margin * 100),
        z: Math.max(40, Math.min(180, Math.round(pt.latency_us / 20) + 45)),
        decision: pt.decision,
        matcher: pt.matcher || "—",
        domain: pt.domain || "—",
        latencyUs: pt.latency_us,
      })),
    [results?.confidence_points],
  );

  const hourly = useMemo(
    () =>
      (results?.hourly_activity ?? []).map((bucket) => ({
        hour: `${String(bucket.hour).padStart(2, "0")}h`,
        execute: bucket.execute,
        friction: bucket.friction,
      })),
    [results?.hourly_activity],
  );

  const latencyBuckets = results?.latency_us?.buckets ?? [];
  const latencySamples = results?.latency_us?.samples ?? 0;

  const rhythmConfig: ChartConfig = {
    execute: { label: "execute", color: "var(--chart-1)" },
    friction: { label: copy.frictionLabel, color: "var(--chart-4)" },
  };
  const latencyConfig: ChartConfig = {
    count: { label: copy.turnsUnit, color: "var(--chart-5)" },
  };
  const scatterConfig: ChartConfig = {
    x: { label: copy.scatterConfidence, color: "var(--chart-1)" },
    y: { label: copy.scatterMargin, color: "var(--chart-2)" },
  };

  return (
    <Card className="mb-4 overflow-visible klar-corr-card">
      <CardHeader className="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
        <div>
          <CardTitle className="flex items-center gap-2 text-base">
            <FlameIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
            {copy.corrTitle}
          </CardTitle>
          <CardDescription>{copy.corrSubtitle}</CardDescription>
        </div>
        <div className="klar-segmented" role="tablist" aria-label={copy.corrTitle}>
          <button
            type="button"
            role="tab"
            aria-selected={lens === "heatmap"}
            className={lens === "heatmap" ? "is-active" : ""}
            onClick={() => setLens("heatmap")}
          >
            <FlameIcon className="size-3.5" />
            <span>{copy.lensHeatmap}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={lens === "scatter"}
            className={lens === "scatter" ? "is-active" : ""}
            onClick={() => setLens("scatter")}
          >
            <ActivityIcon className="size-3.5" />
            <span>{copy.lensScatter}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={lens === "rhythm"}
            className={lens === "rhythm" ? "is-active" : ""}
            onClick={() => setLens("rhythm")}
          >
            <GaugeIcon className="size-3.5" />
            <span>{copy.lensRhythm}</span>
          </button>
        </div>
      </CardHeader>

      <CardContent>
        {lens === "heatmap" ? (
          domains.length === 0 && areas.length === 0 ? (
            <p className="muted text-sm m-0 py-4">{copy.heatmapEmpty}</p>
          ) : (
            <div className={`grid gap-5 ${domains.length > 0 && areas.length > 0 ? "lg:grid-cols-2" : ""}`}>
              {domains.length > 0 ? (
                <div>
                  <h3 className="mb-2.5 text-xs uppercase tracking-wider text-muted-foreground">{copy.domainsHeading}</h3>
                  <div className="klar-corr-grid">
                    {domains.map((row) => (
                      <CorrelationTile key={`d-${row.key}`} row={row} kind="domain" locale={locale} />
                    ))}
                  </div>
                </div>
              ) : null}
              {areas.length > 0 ? (
                <div>
                  <h3 className="mb-2.5 text-xs uppercase tracking-wider text-muted-foreground">{copy.areasHeading}</h3>
                  <div className="klar-corr-grid">
                    {areas.map((row) => (
                      <CorrelationTile key={`a-${row.key}`} row={row} kind="area" locale={locale} />
                    ))}
                  </div>
                </div>
              ) : null}
            </div>
          )
        ) : null}

        {lens === "scatter" ? (
          scatterData.length === 0 ? (
            <p className="muted text-sm m-0 py-4">{copy.scatterEmpty}</p>
          ) : (
            <div className="flex flex-col gap-3">
              <p className="caption m-0">{copy.scatterSafeZone}</p>
              <ChartContainer config={scatterConfig} className="aspect-auto h-[250px] w-full" aria-label={copy.lensScatter}>
                <ScatterChart margin={{ top: 10, right: 16, bottom: 8, left: 0 }}>
                  <CartesianGrid strokeDasharray="3 3" />
                  <XAxis
                    type="number"
                    dataKey="x"
                    domain={[0, 100]}
                    unit="%"
                    name={copy.scatterConfidence}
                    tickLine={false}
                    axisLine={false}
                  />
                  <YAxis
                    type="number"
                    dataKey="y"
                    domain={[0, 100]}
                    unit="%"
                    name={copy.scatterMargin}
                    width={42}
                    tickLine={false}
                    axisLine={false}
                  />
                  <ZAxis type="number" dataKey="z" range={[52, 170]} />
                  <ReferenceArea
                    x1={70}
                    x2={100}
                    y1={15}
                    y2={100}
                    fill="var(--high)"
                    fillOpacity={0.09}
                    strokeOpacity={0}
                  />
                  <ReferenceLine x={70} stroke="var(--high)" strokeDasharray="4 4" strokeOpacity={0.6} />
                  <ReferenceLine y={15} stroke="var(--high)" strokeDasharray="4 4" strokeOpacity={0.6} />
                  <ChartTooltip
                    cursor={{ strokeDasharray: "3 3" }}
                    content={
                      <ChartTooltipContent
                        formatter={(_val, _name, item) => {
                          const p = item?.payload as ScatterDatum | undefined;
                          if (!p) return null;
                          return (
                            <div className="flex flex-col gap-0.5 text-xs">
                              <strong className="font-mono">{p.decision} · {p.matcher}</strong>
                              <span>{copy.scatterConfidence}: {p.x}% · {copy.scatterMargin}: {p.y}%</span>
                              <span className="text-muted-foreground">{p.domain} · {formatLatencyUs(p.latencyUs)}</span>
                            </div>
                          );
                        }}
                      />
                    }
                  />
                  <Scatter data={scatterData} name="turns">
                    {scatterData.map((entry, idx) => (
                      <Cell
                        key={`pt-${idx}`}
                        fill={DECISION_COLOR[entry.decision] || "var(--chart-2)"}
                        fillOpacity={0.85}
                      />
                    ))}
                  </Scatter>
                </ScatterChart>
              </ChartContainer>
              <div className="flex flex-wrap gap-2">
                {(["execute", "confirm", "clarify", "reject", "chat"] as const).map((key) => (
                  <span className="chip text-foreground" key={key}>
                    <span className="size-2.5 rounded-full" style={{ background: DECISION_COLOR[key] }} />
                    {key}
                  </span>
                ))}
              </div>
            </div>
          )
        ) : null}

        {lens === "rhythm" ? (
          <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
            <div className="min-w-0">
              <h3 className="mb-2 text-xs uppercase tracking-wider text-muted-foreground">{copy.rhythmHeading}</h3>
              <ChartContainer config={rhythmConfig} className="aspect-auto h-[220px] w-full" aria-label={copy.rhythmHeading}>
                <BarChart data={hourly} margin={{ left: 0, right: 8, top: 8 }} maxBarSize={18}>
                  <defs>
                    <linearGradient id={`rhythm-ex-${uid}`} x1="0" y1="0" x2="0" y2="1">
                      <stop offset="0%" stopColor="var(--color-execute)" stopOpacity={0.96} />
                      <stop offset="100%" stopColor="var(--color-execute)" stopOpacity={0.68} />
                    </linearGradient>
                    <linearGradient id={`rhythm-fr-${uid}`} x1="0" y1="0" x2="0" y2="1">
                      <stop offset="0%" stopColor="var(--color-friction)" stopOpacity={0.98} />
                      <stop offset="100%" stopColor="var(--color-friction)" stopOpacity={0.72} />
                    </linearGradient>
                  </defs>
                  <CartesianGrid vertical={false} strokeDasharray="3 3" strokeOpacity={0.28} />
                  <XAxis dataKey="hour" tickLine={false} axisLine={false} interval={3} fontSize={11} />
                  <YAxis tickLine={false} axisLine={false} width={28} fontSize={11} />
                  <ChartTooltip cursor={{ fill: "var(--muted)", fillOpacity: 0.3 }} content={<ChartTooltipContent />} />
                  <Bar dataKey="execute" stackId="h" fill={`url(#rhythm-ex-${uid})`} radius={[2, 2, 0, 0]} />
                  <Bar dataKey="friction" stackId="h" fill={`url(#rhythm-fr-${uid})`} radius={[4, 4, 0, 0]} />
                </BarChart>
              </ChartContainer>
            </div>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center justify-between gap-2 mb-2">
                <h3 className="text-xs uppercase tracking-wider text-muted-foreground">{copy.latencyHeading}</h3>
                {latencySamples > 0 && results?.latency_us ? (
                  <div className="flex flex-wrap gap-1.5">
                    <span className="chip mono">p50 {formatLatencyUs(results.latency_us.p50_us)}</span>
                    <span className="chip mono">p90 {formatLatencyUs(results.latency_us.p90_us)}</span>
                    <span className="chip mono">p99 {formatLatencyUs(results.latency_us.p99_us)}</span>
                  </div>
                ) : null}
              </div>
              {latencySamples === 0 ? (
                <p className="muted text-sm m-0 py-4">{copy.latencyEmpty}</p>
              ) : (
                <ChartContainer config={latencyConfig} className="aspect-auto h-[220px] w-full" aria-label={copy.latencyHeading}>
                  <BarChart data={latencyBuckets} margin={{ left: 0, right: 8, top: 16 }} maxBarSize={36}>
                    <defs>
                      <linearGradient id={`lat-grad-${uid}`} x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="var(--color-count)" stopOpacity={0.98} />
                        <stop offset="100%" stopColor="var(--color-count)" stopOpacity={0.62} />
                      </linearGradient>
                    </defs>
                    <CartesianGrid vertical={false} strokeDasharray="3 3" strokeOpacity={0.28} />
                    <XAxis dataKey="label" tickLine={false} axisLine={false} fontSize={11} />
                    <YAxis tickLine={false} axisLine={false} width={28} fontSize={11} />
                    <ChartTooltip cursor={{ fill: "var(--muted)", fillOpacity: 0.3 }} content={<ChartTooltipContent />} />
                    <Bar dataKey="count" fill={`url(#lat-grad-${uid})`} radius={[6, 6, 0, 0]}>
                      <LabelList
                        dataKey="count"
                        position="top"
                        offset={6}
                        className="fill-muted-foreground font-mono text-[11px]"
                        formatter={(val: unknown) => (Number(val) > 0 ? String(val) : "")}
                      />
                    </Bar>
                  </BarChart>
                </ChartContainer>
              )}
            </div>
          </div>
        ) : null}
      </CardContent>
    </Card>
  );
}
