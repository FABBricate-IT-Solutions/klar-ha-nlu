import { HouseIcon, LayoutGridIcon, ListIcon, RadioIcon, SearchIcon } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { api } from "../api";
import { voiceApi, type SatelliteView } from "../components/voice/voiceApi";
import type { Messages } from "../i18n";
import type { Assignment, Dashboard, UiState } from "../types";
import { GraphCanvas, roomSatellites } from "./GraphCanvas";
import { GraphList } from "./GraphList";
import { confidenceColor, flattenHouse, groupHouse, matchesAssignment, type RoomBlock } from "./graphModel";

type FilterMode = "all" | "satellite" | "open";

function SpatialConstellationHero({
  rooms,
  satellites,
  selectedArea,
  onSelectArea,
  de,
}: {
  rooms: RoomBlock[];
  satellites: SatelliteView[];
  selectedArea: string | null;
  onSelectArea: (areaId: string | null) => void;
  de: boolean;
}) {
  const uid = useId().replace(/:/g, "");
  const W = 900;
  const H = 370;
  const CX = W / 2;
  const CY = H / 2 + 4;

  const nodes = useMemo(() => {
    const sorted = [...rooms].sort((a, b) => b.rows.length - a.rows.length).slice(0, 14);
    const n = Math.max(sorted.length, 1);
    const rx = Math.min(335, 225 + n * 10);
    const ry = Math.min(118, 92 + n * 2.5);
    return sorted.map((room, idx) => {
      const angle = (idx / n) * Math.PI * 2 - Math.PI / 2;
      const x = CX + Math.cos(angle) * rx;
      const y = CY + Math.sin(angle) * ry;
      const r = Math.min(27, Math.max(15, 13 + Math.sqrt(room.rows.length) * 3.8));
      const sats = roomSatellites(room, satellites);
      const hasOpen = room.rows.some((row) => row.confidence !== "high");
      const tone = sats.length > 0 ? "var(--cyan)" : hasOpen ? "var(--medium)" : "var(--high)";
      return { room, x, y, r, sats, tone, angle };
    });
  }, [rooms, satellites, CX, CY]);

  const matchedSatIds = useMemo(() => {
    const set = new Set<string>();
    for (const n of nodes) for (const s of n.sats) set.add(s.entity_id);
    return set;
  }, [nodes]);
  const unassignedSats = useMemo(() => satellites.filter((s) => !matchedSatIds.has(s.entity_id)), [satellites, matchedSatIds]);
  const totalDevices = useMemo(() => rooms.reduce((s, r) => s + r.rows.length, 0), [rooms]);

  return (
    <Card className="mb-5 overflow-visible klar-surface-card klar-home-graph-card">
      <CardHeader className="pb-2">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div className="min-w-0">
            <CardTitle className="flex flex-wrap items-center gap-2 text-base">
              <span className="klar-voice-badge-icon" aria-hidden="true">
                <HouseIcon className="size-4" />
              </span>
              <span>{de ? "Raum- & Satelliten-Konstellation" : "Room & Satellite Constellation"}</span>
              <span className="chip mono text-[11px]">
                {rooms.length} {de ? "Räume" : "rooms"} · {totalDevices} {de ? "Geräte" : "devices"}
              </span>
              {satellites.length > 0 ? (
                <span className="chip mono inline-flex items-center gap-1.5 text-[11px] border-cyan-500/35 bg-cyan-500/10 text-cyan-300">
                  <RadioIcon className="size-3" aria-hidden="true" />
                  {satellites.length} {de ? "Klar Voice Satelliten" : "Klar Voice Satellites"}
                </span>
              ) : null}
            </CardTitle>
            <CardDescription className="mt-1">
              {de
                ? "Klicke auf einen Raum, um unten gezielt seine Geräte und Satelliten anzuzeigen."
                : "Click any room node to focus its devices and satellites below."}
            </CardDescription>
          </div>
          {selectedArea ? (
            <Button variant="outline" size="sm" type="button" onClick={() => onSelectArea(null)}>
              {de ? "Alle Räume zeigen" : "Show all rooms"}
            </Button>
          ) : null}
        </div>
      </CardHeader>

      <CardContent className="pt-1">
        <div className="klar-home-graph-canvas">
        <svg viewBox={`0 0 ${W} ${H}`} className="w-full h-auto block" role="img" aria-label="House spatial graph">
          <defs>
            <radialGradient id={`gh-hub-${uid}`} cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="var(--brand)" stopOpacity="0.30" />
              <stop offset="60%" stopColor="var(--brand)" stopOpacity="0.06" />
              <stop offset="100%" stopColor="var(--brand)" stopOpacity="0" />
            </radialGradient>
            <radialGradient id={`gh-sat-${uid}`} cx="50%" cy="50%" r="50%">
              <stop offset="0%" stopColor="var(--cyan)" stopOpacity="0.36" />
              <stop offset="100%" stopColor="var(--cyan)" stopOpacity="0" />
            </radialGradient>
          </defs>

          <ellipse cx={CX} cy={CY} rx={340} ry={128} fill="none" stroke="var(--line)" strokeDasharray="3 6" strokeOpacity={0.55} />
          <ellipse cx={CX} cy={CY} rx={210} ry={78} fill="none" stroke="var(--line)" strokeDasharray="2 5" strokeOpacity={0.35} />
          <circle cx={CX} cy={CY} r={70} fill={`url(#gh-hub-${uid})`} />

          {nodes.map((n) => {
            const focused = !selectedArea || selectedArea === n.room.area_id;
            const mx = (CX + n.x) / 2 + (n.y - CY) * 0.08;
            const my = (CY + n.y) / 2 - (n.x - CX) * 0.04;
            return (
              <path
                key={`e-${n.room.area_id}`}
                d={`M ${CX} ${CY} Q ${mx} ${my} ${n.x} ${n.y}`}
                fill="none"
                stroke={n.sats.length > 0 ? "var(--cyan)" : n.tone}
                strokeWidth={selectedArea === n.room.area_id ? 2.4 : n.sats.length > 0 ? 1.8 : 1.15}
                strokeOpacity={focused ? (n.sats.length > 0 ? 0.72 : 0.35) : 0.12}
              />
            );
          })}

          {nodes.map((n) => {
            const isSel = selectedArea === n.room.area_id;
            const dimmed = Boolean(selectedArea && !isSel);
            const hasSat = n.sats.length > 0;
            const activeSat = n.sats.some((s) => s.state === "listening" || s.state === "processing" || s.state === "responding");
            const dotCount = Math.min(n.room.rows.length, 10);
            const labelAbove = n.y < CY - 30;
            const labelY = labelAbove ? n.y - n.r - (hasSat ? 20 : 16) : n.y + n.r + (hasSat ? 24 : 20);

            return (
              <g
                key={n.room.area_id}
                className="cursor-pointer"
                opacity={dimmed ? 0.32 : 1}
                onClick={() => onSelectArea(isSel ? null : n.room.area_id)}
              >
                {hasSat ? (
                  <>
                    <circle cx={n.x} cy={n.y} r={n.r + 15} fill={`url(#gh-sat-${uid})`} />
                    <circle
                      cx={n.x}
                      cy={n.y}
                      r={n.r + 7}
                      fill="none"
                      stroke={activeSat ? "var(--brand)" : "var(--cyan)"}
                      strokeWidth={activeSat ? 1.8 : 1.3}
                      strokeDasharray={activeSat ? undefined : "4 3"}
                    />
                  </>
                ) : null}

                {n.room.rows.slice(0, dotCount).map((row, di) => {
                  const da = n.angle - 0.8 + (di / Math.max(dotCount - 1, 1)) * 1.6;
                  const dr = n.r + (hasSat ? 12 : 8);
                  return (
                    <circle
                      key={row.entity_id}
                      cx={n.x + Math.cos(da) * dr}
                      cy={n.y + Math.sin(da) * dr}
                      r={2.3}
                      fill={confidenceColor(row.confidence)}
                      opacity={0.9}
                    />
                  );
                })}

                <circle
                  cx={n.x}
                  cy={n.y}
                  r={n.r}
                  fill="var(--surface)"
                  stroke={isSel ? "var(--brand)" : n.tone}
                  strokeWidth={isSel ? 2.8 : hasSat ? 2.2 : 1.5}
                />
                <text x={n.x} y={n.y + 4} textAnchor="middle" className="fill-foreground font-mono text-[11.5px] font-semibold">
                  {n.room.rows.length}
                </text>
                {hasSat ? (
                  <g transform={`translate(${n.x + n.r * 0.72}, ${n.y - n.r * 0.72})`}>
                    <circle r={6.5} fill="var(--bg)" stroke="var(--cyan)" strokeWidth={1.6} />
                    <circle r={2.6} fill={activeSat ? "var(--brand)" : "var(--cyan)"} />
                  </g>
                ) : null}
                <text
                  x={n.x}
                  y={labelY}
                  textAnchor="middle"
                  className={`text-[11px] ${isSel ? "fill-primary font-semibold" : "fill-muted-foreground"}`}
                >
                  {n.room.name}
                </text>
              </g>
            );
          })}

          <g className="cursor-pointer" onClick={() => onSelectArea(null)}>
            <circle cx={CX} cy={CY} r={34} fill="var(--surface)" stroke="var(--brand)" strokeWidth={2.2} />
            <circle cx={CX} cy={CY} r={26} fill="var(--brand-soft)" />
            <text x={CX} y={CY - 2} textAnchor="middle" className="fill-foreground text-[13px] font-semibold">
              Klar!
            </text>
            <text x={CX} y={CY + 13} textAnchor="middle" className="fill-primary font-mono text-[10px]">
              {totalDevices}
            </text>
          </g>
        </svg>

        {satellites.length > 0 ? (
          <div className="flex flex-wrap items-center gap-2 border-t border-border/50 pt-2.5 mt-2">
            <span className="text-[11px] font-medium text-muted-foreground">
              {de ? "Aktive Klar Voice Satelliten:" : "Klar Voice Satellites:"}
            </span>
            {satellites.map((sat) => {
              const active = sat.state === "listening" || sat.state === "processing" || sat.state === "responding";
              const isUnassigned = unassignedSats.some((u) => u.entity_id === sat.entity_id);
              return (
                <span key={sat.entity_id} className={`klar-graph-sat-pill ${active ? "is-active" : ""}`}>
                  <RadioIcon className="size-3 shrink-0" aria-hidden="true" />
                  <span className="min-w-0 truncate">{sat.name}</span>
                  {sat.area ? (
                    <span className="shrink-0 whitespace-nowrap text-[10px] opacity-75">· {sat.area}</span>
                  ) : isUnassigned ? (
                    <span className="shrink-0 whitespace-nowrap text-[10px] opacity-65">· {de ? "kein Raum" : "unassigned"}</span>
                  ) : null}
                  <span className="mono shrink-0 whitespace-nowrap text-[10px] opacity-90">{sat.state}</span>
                </span>
              );
            })}
          </div>
        ) : null}
        </div>
      </CardContent>
    </Card>
  );
}

export function GraphPage({
  data,
  ui,
  t,
  onUi,
  onInspect,
  activeId,
  subnav,
}: {
  data: Dashboard;
  ui: UiState;
  t: Messages;
  onUi: (ui: UiState) => void;
  onInspect: (row: Assignment) => void;
  activeId?: string;
  subnav?: ReactNode;
}) {
  const [query, setQuery] = useState("");
  const [areaFloor, setAreaFloor] = useState<Record<string, string>>({});
  const [satellites, setSatellites] = useState<SatelliteView[]>([]);
  const [cursorId, setCursorId] = useState(activeId || "");
  const [selectedArea, setSelectedArea] = useState<string | null>(null);
  const [filterMode, setFilterMode] = useState<FilterMode>("all");
  const [viewMode, setViewMode] = useState<"bento" | "list">("bento");
  const searchRef = useRef<HTMLInputElement>(null);
  const uiRef = useRef(ui);
  uiRef.current = ui;

  const de = t.graph === "Haus-Graph" || t.open === "offen";

  useEffect(() => {
    let alive = true;
    voiceApi
      .satellites()
      .then((rows) => {
        if (alive) setSatellites(rows);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    if (activeId) setCursorId(activeId);
  }, [activeId]);

  useEffect(() => {
    if ((data.floors ?? []).length === 0) return;
    let live = true;
    api
      .gaps()
      .then((gaps) => {
        if (!live) return;
        const next: Record<string, string> = {};
        for (const room of gaps.rooms) {
          if (room.floor_id) next[room.area_id] = room.floor_id;
        }
        setAreaFloor(next);
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [data.floors]);

  const filtered = useMemo(
    () => data.assignment.filter((row) => matchesAssignment(row, query, [t[row.confidence]])),
    [data.assignment, query, t],
  );
  const mapTree = useMemo(() => groupHouse(data.assignment, data, areaFloor), [data, areaFloor]);
  const listTree = useMemo(() => groupHouse(filtered, data, areaFloor), [filtered, data, areaFloor]);
  const listRows = useMemo(() => flattenHouse(listTree), [listTree]);
  const allRooms = useMemo(() => {
    const out: RoomBlock[] = [];
    for (const f of mapTree.floors) out.push(...f.rooms);
    out.push(...mapTree.loose);
    return out;
  }, [mapTree]);

  const openTotal = useMemo(
    () => data.assignment.filter((r) => r.confidence !== "high" && !ui.dismissed.includes(r.entity_id)).length,
    [data.assignment, ui.dismissed],
  );

  useEffect(() => {
    if (listRows.some((row) => row.entity_id === cursorId)) return;
    setCursorId(listRows[0]?.entity_id || "");
  }, [cursorId, listRows]);

  const moveNode = (entityId: string, x: number, y: number) => {
    const current = uiRef.current;
    onUi({ ...current, graph: { ...current.graph, [entityId]: { x, y } } });
  };

  return (
    <div className="page">
      <section className="klar-settings-hero mb-5">
        <div className="flex flex-col gap-1.5 min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <HouseIcon className="size-4" />
            </span>
            <h1 className="m-0">{t.graph}</h1>
          </div>
          <p className="muted m-0 text-sm">{t.graphHint}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            className={viewMode === "bento" ? "primary text-xs" : "secondary text-xs"}
            onClick={() => setViewMode("bento")}
          >
            <LayoutGridIcon className="size-3.5" aria-hidden="true" />
            {de ? "Räume" : "Rooms"}
          </button>
          <button
            type="button"
            className={viewMode === "list" ? "primary text-xs" : "secondary text-xs"}
            onClick={() => setViewMode("list")}
          >
            <ListIcon className="size-3.5" aria-hidden="true" />
            {de ? "Liste" : "List"}
          </button>
        </div>
      </section>
      {subnav}

      {/* Top Interactive Spatial Constellation Hero */}
      {allRooms.length > 0 ? (
        <SpatialConstellationHero
          rooms={allRooms}
          satellites={satellites}
          selectedArea={selectedArea}
          onSelectArea={setSelectedArea}
          de={de}
        />
      ) : null}

      {/* Unified Filter & Search Strip */}
      <div className="klar-graph-toolbar mb-4">
        <div className="relative flex-1 min-w-[200px]">
          <SearchIcon className="size-3.5 text-muted-foreground absolute start-3 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            ref={searchRef}
            value={query}
            autoComplete="off"
            placeholder={t.searchDevice}
            onChange={(e) => setQuery(e.target.value)}
            className="input-with-icon w-full pe-3 py-2 text-xs rounded-lg border border-border bg-background"
          />
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            className={`chip ${filterMode === "all" && !selectedArea ? "on" : ""}`}
            onClick={() => {
              setFilterMode("all");
              setSelectedArea(null);
            }}
          >
            {de ? "Alle" : "All"} ({data.assignment.length})
          </button>
          {satellites.length > 0 ? (
            <button
              type="button"
              className={`chip ${filterMode === "satellite" ? "on" : ""}`}
              onClick={() => setFilterMode((m) => (m === "satellite" ? "all" : "satellite"))}
            >
              <RadioIcon className="size-3 inline mr-1" />
              {de ? "Mit Satellit" : "With satellite"}
            </button>
          ) : null}
          {openTotal > 0 ? (
            <button
              type="button"
              className={`chip ${filterMode === "open" ? "on" : ""}`}
              onClick={() => setFilterMode((m) => (m === "open" ? "all" : "open"))}
            >
              {openTotal} {t.open}
            </button>
          ) : null}
        </div>
      </div>

      {viewMode === "bento" ? (
        <GraphCanvas
          tree={mapTree}
          ui={ui}
          t={t}
          query={query}
          cursorId={cursorId}
          selectedArea={selectedArea}
          filterMode={filterMode}
          satellites={satellites}
          onInspect={onInspect}
          onMove={moveNode}
        />
      ) : (
        <GraphList
          tree={listTree}
          rows={listRows}
          t={t}
          query={query}
          cursorId={cursorId}
          searchRef={searchRef}
          onQuery={setQuery}
          onCursor={setCursorId}
          onInspect={onInspect}
        />
      )}
    </div>
  );
}
