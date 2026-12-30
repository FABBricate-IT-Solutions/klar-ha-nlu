import { ArrowRightIcon, HouseIcon } from "lucide-react";
import { useId, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { Messages } from "../../i18n";
import type { Dashboard as DashboardData } from "../../types";

type RoomNode = {
  area_id: string;
  name: string;
  count: number;
  high: number;
  medium: number;
  low: number;
  x: number;
  y: number;
  r: number;
  tone: "high" | "medium" | "low";
  angle: number;
  dots: { x: number; y: number; color: string }[];
};

const CX = 380;
const CY = 200;

function toneColor(tone: "high" | "medium" | "low"): string {
  if (tone === "low") return "var(--danger)";
  if (tone === "medium") return "var(--medium)";
  return "var(--high)";
}

export function HomeGraphSpotlight({
  view,
  t,
  locale,
  onOpenGraph,
}: {
  view: DashboardData;
  t: Messages;
  locale: string;
  onOpenGraph?: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const uid = useId().replace(/:/g, "");
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  const nodes = useMemo<RoomNode[]>(() => {
    const rooms = [...view.rooms]
      .filter((r) => r.count > 0)
      .sort((a, b) => b.count - a.count)
      .slice(0, 12);
    if (rooms.length === 0) return [];
    const maxCount = Math.max(1, ...rooms.map((r) => r.count));
    return rooms.map((room, idx) => {
      const angle = (idx / rooms.length) * Math.PI * 2 - Math.PI / 2;
      const rx = rooms.length <= 6 ? 215 : idx % 2 === 0 ? 255 : 190;
      const ry = rooms.length <= 6 ? 128 : idx % 2 === 0 ? 142 : 108;
      const x = CX + Math.cos(angle) * rx;
      const y = CY + Math.sin(angle) * ry;
      const r = 18 + Math.round((room.count / maxCount) * 12);
      const tone: "high" | "medium" | "low" =
        room.low > 0 ? "low" : room.medium > 0 ? "medium" : "high";

      // Satellite constellation dots around each room representing its exposed devices
      const dotCount = Math.min(room.count, 10);
      const dots: { x: number; y: number; color: string }[] = [];
      for (let d = 0; d < dotCount; d++) {
        const a = angle - 0.9 + (d / Math.max(1, dotCount - 1)) * 1.8;
        const dist = r + 11;
        const color =
          d < room.high
            ? "var(--high)"
            : d < room.high + room.medium
              ? "var(--medium)"
              : "var(--danger)";
        dots.push({ x: x + Math.cos(a) * dist, y: y + Math.sin(a) * dist, color });
      }
      return {
        area_id: room.area_id,
        name: room.name,
        count: room.count,
        high: room.high,
        medium: room.medium,
        low: room.low,
        x,
        y,
        r,
        tone,
        angle,
        dots,
      };
    });
  }, [view.rooms]);

  if (nodes.length === 0) return null;

  const active = nodes.find((n) => n.area_id === hoveredId) ?? null;

  return (
    <Card className="mb-5 overflow-visible klar-surface-card klar-home-graph-card">
      <CardHeader className="pb-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <span className="klar-voice-badge-icon" aria-hidden="true">
                <HouseIcon className="size-4" />
              </span>
              <span>{de ? "Haus-Topologie" : "Home Topology"}</span>
              <span className="chip mono text-[11px]">
                {view.counts.rooms} {t.rooms} · {view.counts.assist} {de ? "Geräte" : "devices"}
              </span>
            </CardTitle>
            <CardDescription className="mt-1">
              {active
                ? `${active.name}: ${active.count} ${de ? "Geräte" : "devices"} · ${active.high} ${t.high}${active.medium ? ` · ${active.medium} ${t.medium}` : ""}${active.low ? ` · ${active.low} ${t.low}` : ""}`
                : de
                  ? "Räume, Geräte-Konstellationen und Erkennungssicherheit deines Smart Homes auf einen Blick."
                  : "Rooms, device constellations, and NLU readiness across your smart home at a glance."}
            </CardDescription>
          </div>
          {onOpenGraph ? (
            <Button variant="outline" size="sm" type="button" onClick={onOpenGraph}>
              {t.graph}
              <ArrowRightIcon className="size-3.5" />
            </Button>
          ) : null}
        </div>
      </CardHeader>

      <CardContent className="pt-1">
        <div className="klar-home-graph-canvas">
          <svg
            viewBox="0 0 760 400"
            className="h-auto w-full max-h-[340px]"
            role="img"
            aria-label={de ? "Haus-Topologie-Graph" : "Home topology graph"}
          >
            <defs>
              <radialGradient id={`hub-glow-${uid}`} cx="50%" cy="50%" r="50%">
                <stop offset="0%" stopColor="var(--brand)" stopOpacity="0.34" />
                <stop offset="65%" stopColor="var(--brand)" stopOpacity="0.08" />
                <stop offset="100%" stopColor="var(--brand)" stopOpacity="0" />
              </radialGradient>
            </defs>

            {/* Concentric orbital rings */}
            <ellipse cx={CX} cy={CY} rx={120} ry={72} fill="none" stroke="var(--line)" strokeOpacity={0.35} strokeDasharray="3 5" />
            <ellipse cx={CX} cy={CY} rx={215} ry={128} fill="none" stroke="var(--line)" strokeOpacity={0.28} strokeDasharray="2 6" />

            {/* Soft core aura */}
            <circle cx={CX} cy={CY} r={88} fill={`url(#hub-glow-${uid})`} />

            {/* Curved bezier links from Klar Hub to every Room */}
            {nodes.map((node) => {
              const isHot = hoveredId === node.area_id;
              const isDim = hoveredId !== null && !isHot;
              const midX = (CX + node.x) / 2 + (node.y - CY) * 0.12;
              const midY = (CY + node.y) / 2 - (node.x - CX) * 0.08;
              const color = toneColor(node.tone);
              return (
                <path
                  key={`link-${node.area_id}`}
                  d={`M ${CX} ${CY} Q ${midX} ${midY} ${node.x} ${node.y}`}
                  fill="none"
                  stroke={color}
                  strokeWidth={isHot ? 2.6 : 1.4}
                  strokeOpacity={isDim ? 0.15 : isHot ? 0.92 : 0.45}
                />
              );
            })}

            {/* Room nodes + device constellations */}
            {nodes.map((node) => {
              const isHot = hoveredId === node.area_id;
              const isDim = hoveredId !== null && !isHot;
              const color = toneColor(node.tone);
              const labelY = node.y >= CY ? node.y + node.r + 24 : node.y - node.r - 18;
              const shortName = node.name.length > 16 ? `${node.name.slice(0, 15)}…` : node.name;
              return (
                <g
                  key={node.area_id}
                  className="cursor-pointer transition-opacity"
                  style={{ opacity: isDim ? 0.35 : 1 }}
                  onMouseEnter={() => setHoveredId(node.area_id)}
                  onMouseLeave={() => setHoveredId(null)}
                  onClick={() => onOpenGraph?.()}
                >
                  {node.dots.map((dot, idx) => (
                    <circle
                      key={idx}
                      cx={dot.x}
                      cy={dot.y}
                      r={isHot ? 3 : 2.3}
                      fill={dot.color}
                      fillOpacity={0.85}
                    />
                  ))}
                  <circle
                    cx={node.x}
                    cy={node.y}
                    r={node.r + (isHot ? 4 : 0)}
                    fill="var(--surface)"
                    stroke={color}
                    strokeWidth={isHot ? 2.5 : 1.6}
                  />
                  <text
                    x={node.x}
                    y={node.y + 4}
                    textAnchor="middle"
                    className="fill-foreground font-mono text-[12px] font-semibold"
                  >
                    {node.count}
                  </text>
                  <text
                    x={node.x}
                    y={labelY}
                    textAnchor="middle"
                    className="fill-muted-foreground text-[11px] font-medium"
                  >
                    {shortName}
                  </text>
                </g>
              );
            })}

            {/* Central Klar! Core Hub */}
            <g className="cursor-pointer" onClick={() => onOpenGraph?.()}>
              <circle cx={CX} cy={CY} r={34} fill="var(--surface)" stroke="var(--brand)" strokeWidth={2.2} />
              <circle cx={CX} cy={CY} r={26} fill="var(--brand-soft)" />
              <text x={CX} y={CY - 2} textAnchor="middle" className="fill-foreground text-[13px] font-semibold">
                Klar!
              </text>
              <text x={CX} y={CY + 13} textAnchor="middle" className="fill-primary font-mono text-[10px]">
                {view.counts.assist}
              </text>
            </g>
          </svg>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 text-[11px] text-muted-foreground">
            <div className="flex flex-wrap items-center gap-3">
              <span className="inline-flex items-center gap-1.5">
                <span className="size-2 rounded-full" style={{ background: "var(--high)" }} />
                {t.high} ({view.counts.high})
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span className="size-2 rounded-full" style={{ background: "var(--medium)" }} />
                {t.medium} ({view.counts.medium})
              </span>
              {view.counts.low > 0 ? (
                <span className="inline-flex items-center gap-1.5">
                  <span className="size-2 rounded-full" style={{ background: "var(--danger)" }} />
                  {t.low} ({view.counts.low})
                </span>
              ) : null}
            </div>
            <span className="mono">{de ? "Klick auf Raum → Graph öffnen" : "Click any room → open Graph"}</span>
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
