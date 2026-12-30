import { useId } from "react";
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  LabelList,
  Pie,
  PieChart,
  XAxis,
  YAxis,
} from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart";

type Slice = { label: string; value: number; fill: string; grad: string };

function trimAxisLabel(value: unknown, max = 14): string {
  const text = String(value ?? "");
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
}

export function Donut({
  high,
  medium,
  low,
  readyLabel = "ready",
}: {
  high: number;
  medium: number;
  low: number;
  readyLabel?: string;
}) {
  const uid = useId().replace(/:/g, "");
  const data: Slice[] = [
    { label: "high", value: high, fill: "var(--chart-1)", grad: `donut-hi-${uid}` },
    { label: "medium", value: medium, fill: "var(--chart-3)", grad: `donut-md-${uid}` },
    { label: "low", value: low, fill: "var(--chart-4)", grad: `donut-lo-${uid}` },
  ].filter((item) => item.value > 0);
  const total = high + medium + low || 1;
  const pct = Math.round((high / total) * 100);
  const config: ChartConfig = {
    high: { label: "high", color: "var(--chart-1)" },
    medium: { label: "medium", color: "var(--chart-3)" },
    low: { label: "low", color: "var(--chart-4)" },
  };
  return (
    <div className="flex flex-col items-center gap-3">
      <div className="relative mx-auto h-[220px] w-full max-w-[220px]">
        <ChartContainer
          config={config}
          className="aspect-auto h-[220px] w-full"
          initialDimension={{ width: 220, height: 220 }}
          aria-label="confidence"
        >
          <PieChart margin={{ top: 4, right: 4, bottom: 4, left: 4 }}>
            <defs>
              <linearGradient id={`donut-hi-${uid}`} x1="0" y1="0" x2="1" y2="1">
                <stop offset="0%" stopColor="var(--chart-1)" stopOpacity={1} />
                <stop offset="100%" stopColor="var(--chart-1)" stopOpacity={0.72} />
              </linearGradient>
              <linearGradient id={`donut-md-${uid}`} x1="0" y1="0" x2="1" y2="1">
                <stop offset="0%" stopColor="var(--chart-3)" stopOpacity={1} />
                <stop offset="100%" stopColor="var(--chart-3)" stopOpacity={0.74} />
              </linearGradient>
              <linearGradient id={`donut-lo-${uid}`} x1="0" y1="0" x2="1" y2="1">
                <stop offset="0%" stopColor="var(--chart-4)" stopOpacity={1} />
                <stop offset="100%" stopColor="var(--chart-4)" stopOpacity={0.74} />
              </linearGradient>
            </defs>
            <ChartTooltip content={<ChartTooltipContent hideLabel />} />
            <Pie
              data={data.length ? data : [{ label: "empty", value: 1, fill: "var(--surface-2)", grad: "" }]}
              dataKey="value"
              nameKey="label"
              cx="50%"
              cy="50%"
              startAngle={90}
              endAngle={-270}
              innerRadius="64%"
              outerRadius="86%"
              cornerRadius={6}
              stroke="var(--surface)"
              strokeWidth={2}
              paddingAngle={data.length > 1 ? 3 : 0}
              animationDuration={420}
            >
              {(data.length ? data : [{ label: "empty", value: 1, fill: "var(--surface-2)", grad: "" }]).map((item) => (
                <Cell key={item.label} fill={item.grad ? `url(#${item.grad})` : item.fill} />
              ))}
            </Pie>
          </PieChart>
        </ChartContainer>
        <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center">
          <span className="text-3xl font-semibold tracking-tight tabular">{pct}%</span>
          <span className="text-xs font-medium text-muted-foreground">{readyLabel}</span>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-center gap-2 text-xs">
        <span className="chip inline-flex items-center gap-1.5">
          <span className="size-2 rounded-full" style={{ background: "var(--chart-1)" }} />
          <span className="mono font-medium text-foreground">{high}</span>
        </span>
        <span className="chip inline-flex items-center gap-1.5">
          <span className="size-2 rounded-full" style={{ background: "var(--chart-3)" }} />
          <span className="mono font-medium text-foreground">{medium}</span>
        </span>
        <span className="chip inline-flex items-center gap-1.5">
          <span className="size-2 rounded-full" style={{ background: "var(--chart-4)" }} />
          <span className="mono font-medium text-foreground">{low}</span>
        </span>
      </div>
    </div>
  );
}

export function Bars({
  data,
  unit = "",
  colors,
  tone = "brand",
}: {
  data: { label: string; value: number }[];
  unit?: string;
  colors?: string[];
  tone?: "brand" | "emerald" | "cyan";
}) {
  const uid = useId().replace(/:/g, "");
  const baseColor = tone === "emerald" ? "var(--chart-1)" : tone === "cyan" ? "var(--chart-5)" : "var(--chart-2)";
  const config: ChartConfig = {
    value: { label: unit || "value", color: baseColor },
  };
  const rows = data.length ? data : [{ label: "—", value: 0 }];
  const height = Math.max(220, rows.length * 32);
  const suffix = unit === "%" ? "%" : unit ? ` ${unit}` : "";
  return (
    <ChartContainer
      config={config}
      className="aspect-auto w-full"
      style={{ height }}
      initialDimension={{ width: 320, height }}
    >
      <BarChart data={rows} layout="vertical" accessibilityLayer margin={{ left: 4, right: 44, top: 2, bottom: 2 }}>
        <defs>
          <linearGradient id={`bar-grad-${uid}`} x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor={baseColor} stopOpacity={0.72} />
            <stop offset="100%" stopColor={baseColor} stopOpacity={1} />
          </linearGradient>
        </defs>
        <CartesianGrid horizontal={false} strokeDasharray="3 3" strokeOpacity={0.28} />
        <XAxis type="number" hide />
        <YAxis
          type="category"
          dataKey="label"
          width={112}
          tickLine={false}
          axisLine={false}
          fontSize={12}
          tickFormatter={(value) => trimAxisLabel(value)}
        />
        <ChartTooltip cursor={{ fill: "var(--muted)", fillOpacity: 0.3 }} content={<ChartTooltipContent />} />
        <Bar
          dataKey="value"
          barSize={18}
          fill={`url(#bar-grad-${uid})`}
          background={{ fill: "var(--surface-2)", fillOpacity: 0.45, radius: 6 }}
          radius={[6, 6, 6, 6]}
        >
          {colors
            ? rows.map((row, idx) => (
                <Cell key={`${row.label}-${idx}`} fill={colors[idx % colors.length]} />
              ))
            : null}
          <LabelList
            dataKey="value"
            position="right"
            offset={8}
            className="fill-muted-foreground font-mono text-[11px]"
            formatter={(val: unknown) => {
              const num = Number(val);
              if (!Number.isFinite(num)) return "";
              return `${num}${suffix}`;
            }}
          />
        </Bar>
      </BarChart>
    </ChartContainer>
  );
}

export function AreaTrend({ data, unit = "turns" }: { data: { day: string; count: number }[]; unit?: string }) {
  const gradientId = `area-${useId().replace(/:/g, "")}`;
  const points = data.length ? data : [{ day: "—", count: 0 }];
  const config: ChartConfig = {
    count: { label: unit, color: "var(--chart-2)" },
  };
  const showDots = points.length <= 14;
  return (
    <ChartContainer config={config} className="aspect-auto h-[210px] w-full">
      <AreaChart data={points} accessibilityLayer margin={{ left: 6, right: 12, top: 8, bottom: 0 }}>
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--color-count)" stopOpacity={0.44} />
            <stop offset="58%" stopColor="var(--color-count)" stopOpacity={0.14} />
            <stop offset="100%" stopColor="var(--color-count)" stopOpacity={0.01} />
          </linearGradient>
        </defs>
        <CartesianGrid vertical={false} strokeDasharray="3 3" strokeOpacity={0.28} />
        <XAxis dataKey="day" tickLine={false} axisLine={false} fontSize={11} tickFormatter={(value) => String(value).slice(-5)} />
        <YAxis tickLine={false} axisLine={false} fontSize={11} width={28} />
        <ChartTooltip content={<ChartTooltipContent />} />
        <Area
          dataKey="count"
          type="monotone"
          fill={`url(#${gradientId})`}
          stroke="var(--color-count)"
          strokeWidth={2.5}
          dot={showDots ? { r: 3, fill: "var(--color-count)", strokeWidth: 1.5, stroke: "var(--surface)" } : false}
          activeDot={{ r: 5, fill: "var(--color-count)", strokeWidth: 2, stroke: "var(--surface)" }}
        />
      </AreaChart>
    </ChartContainer>
  );
}

export type MixRow = { day: string; execute: number; confirm: number; clarify: number; reject: number; chat: number };

const MIX_KEYS = ["execute", "confirm", "clarify", "reject", "chat"] as const;

const MIX_CONFIG: ChartConfig = {
  execute: { label: "execute", color: "var(--chart-1)" },
  confirm: { label: "confirm", color: "var(--chart-2)" },
  clarify: { label: "clarify", color: "var(--chart-3)" },
  reject: { label: "reject", color: "var(--chart-4)" },
  chat: { label: "chat", color: "var(--chart-5)" },
};

export function DecisionMix({ data, unit }: { data: MixRow[]; unit: string }) {
  const uid = useId().replace(/:/g, "");
  const rows = data.length ? data : [{ day: "—", execute: 0, confirm: 0, clarify: 0, reject: 0, chat: 0 }];
  return (
    <ChartContainer config={MIX_CONFIG} className="aspect-auto h-[220px] w-full" aria-label="decision mix" data-unit={unit}>
      <BarChart data={rows} accessibilityLayer margin={{ left: 6, right: 10, top: 6, bottom: 0 }} maxBarSize={38}>
        <defs>
          {MIX_KEYS.map((key) => (
            <linearGradient key={key} id={`mix-${key}-${uid}`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={`var(--color-${key})`} stopOpacity={0.98} />
              <stop offset="100%" stopColor={`var(--color-${key})`} stopOpacity={0.72} />
            </linearGradient>
          ))}
        </defs>
        <CartesianGrid vertical={false} strokeDasharray="3 3" strokeOpacity={0.28} />
        <XAxis dataKey="day" tickLine={false} axisLine={false} fontSize={11} tickFormatter={(value) => String(value).slice(-5)} />
        <YAxis tickLine={false} axisLine={false} fontSize={11} width={28} />
        <ChartTooltip cursor={{ fill: "var(--muted)", fillOpacity: 0.3 }} content={<ChartTooltipContent />} />
        {MIX_KEYS.map((key, index) => (
          <Bar
            key={key}
            dataKey={key}
            stackId="mix"
            fill={`url(#mix-${key}-${uid})`}
            radius={index === MIX_KEYS.length - 1 ? [5, 5, 0, 0] : [2, 2, 0, 0]}
          />
        ))}
      </BarChart>
    </ChartContainer>
  );
}

const STAGE_PALETTE = ["var(--chart-5)", "var(--chart-1)", "var(--chart-2)", "var(--chart-3)", "var(--chart-4)"];

export function StageBars({ data, unit }: { data: { label: string; value: number }[]; unit: string }) {
  return <Bars data={data} unit={unit} tone="cyan" colors={STAGE_PALETTE} />;
}

export type LlmMixRow = { day: string; refine: number; assist: number; chat: number };

const LLM_MIX_KEYS = ["refine", "assist", "chat"] as const;

const LLM_MIX_CONFIG: ChartConfig = {
  refine: { label: "refine", color: "var(--chart-1)" },
  assist: { label: "assist", color: "var(--chart-2)" },
  chat: { label: "chat", color: "var(--chart-5)" },
};

export function LlmMix({ data, unit }: { data: LlmMixRow[]; unit: string }) {
  const uid = useId().replace(/:/g, "");
  const rows = data.length ? data : [{ day: "—", refine: 0, assist: 0, chat: 0 }];
  return (
    <ChartContainer config={LLM_MIX_CONFIG} className="aspect-auto h-[220px] w-full" aria-label="llm mix" data-unit={unit}>
      <BarChart data={rows} accessibilityLayer margin={{ left: 6, right: 10, top: 6, bottom: 0 }} maxBarSize={38}>
        <defs>
          {LLM_MIX_KEYS.map((key) => (
            <linearGradient key={key} id={`llm-${key}-${uid}`} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor={`var(--color-${key})`} stopOpacity={0.98} />
              <stop offset="100%" stopColor={`var(--color-${key})`} stopOpacity={0.72} />
            </linearGradient>
          ))}
        </defs>
        <CartesianGrid vertical={false} strokeDasharray="3 3" strokeOpacity={0.28} />
        <XAxis dataKey="day" tickLine={false} axisLine={false} fontSize={11} tickFormatter={(value) => String(value).slice(-5)} />
        <YAxis tickLine={false} axisLine={false} fontSize={11} width={28} />
        <ChartTooltip cursor={{ fill: "var(--muted)", fillOpacity: 0.3 }} content={<ChartTooltipContent />} />
        {LLM_MIX_KEYS.map((key, index) => (
          <Bar
            key={key}
            dataKey={key}
            stackId="llm"
            fill={`url(#llm-${key}-${uid})`}
            radius={index === LLM_MIX_KEYS.length - 1 ? [5, 5, 0, 0] : [2, 2, 0, 0]}
          />
        ))}
      </BarChart>
    </ChartContainer>
  );
}
