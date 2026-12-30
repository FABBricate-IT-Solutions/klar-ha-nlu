import {
  ActivityIcon,
  BlindsIcon,
  BotIcon,
  GaugeIcon,
  LightbulbIcon,
  PlugIcon,
  RadioIcon,
  SpeakerIcon,
  ThermometerIcon,
  TvIcon,
} from "lucide-react";
import type { ReactNode } from "react";
import type { SatelliteView } from "../components/voice/voiceApi";
import type { Messages } from "../i18n";
import type { Assignment, UiState } from "../types";
import { confidenceColor, type HouseTree, type RoomBlock } from "./graphModel";

export function normMatch(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9äöüß]+/g, "");
}

export function roomSatellites(block: RoomBlock, satellites: SatelliteView[]): SatelliteView[] {
  const a = normMatch(block.area_id);
  const r = normMatch(block.name);
  return satellites.filter((sat) => {
    if (sat.area) {
      const sa = normMatch(sat.area);
      if (sa === a || sa === r) return true;
    }
    const sn = normMatch(sat.name);
    const se = normMatch(sat.entity_id);
    return (r.length >= 3 && (sn.includes(r) || se.includes(r))) || (a.length >= 3 && (sn.includes(a) || se.includes(a)));
  });
}

function domainIcon(entityId: string): ReactNode {
  const domain = entityId.split(".")[0] || "";
  const cls = "size-3.5 shrink-0";
  switch (domain) {
    case "light":
      return <LightbulbIcon className={cls} aria-hidden="true" />;
    case "climate":
      return <ThermometerIcon className={cls} aria-hidden="true" />;
    case "media_player":
      return <TvIcon className={cls} aria-hidden="true" />;
    case "vacuum":
      return <BotIcon className={cls} aria-hidden="true" />;
    case "cover":
      return <BlindsIcon className={cls} aria-hidden="true" />;
    case "switch":
      return <PlugIcon className={cls} aria-hidden="true" />;
    case "assist_satellite":
      return <RadioIcon className={cls} aria-hidden="true" />;
    case "speaker":
      return <SpeakerIcon className={cls} aria-hidden="true" />;
    case "binary_sensor":
      return <ActivityIcon className={cls} aria-hidden="true" />;
    default:
      return <GaugeIcon className={cls} aria-hidden="true" />;
  }
}

type GraphCanvasProps = {
  tree: HouseTree;
  ui: UiState;
  t: Messages;
  query: string;
  cursorId?: string;
  selectedArea?: string | null;
  filterMode?: "all" | "satellite" | "open";
  satellites?: SatelliteView[];
  onInspect: (row: Assignment) => void;
  onMove: (entityId: string, x: number, y: number) => void;
};

function DeviceChip({
  row,
  t,
  query,
  cursorId,
  onInspect,
}: {
  row: Assignment;
  t: Messages;
  query: string;
  cursorId?: string;
  onInspect: (row: Assignment) => void;
}) {
  const q = query.trim().toLowerCase();
  const match =
    !q ||
    [row.name, row.entity_id, row.area || "", row.aliases.join(" "), t[row.confidence]]
      .join(" ")
      .toLowerCase()
      .includes(q);
  const active = row.entity_id === cursorId;
  const color = confidenceColor(row.confidence);

  return (
    <button
      type="button"
      className={`klar-graph-device-chip ${active ? "is-active" : ""}`}
      data-entity={row.entity_id}
      aria-label={row.name}
      onClick={() => onInspect(row)}
      style={{
        opacity: match ? 1 : 0.32,
        borderColor: active ? "var(--brand)" : row.confidence !== "high" ? color : undefined,
      }}
    >
      <span
        className="klar-graph-device-icon"
        style={{ color, background: `color-mix(in srgb, ${color} 14%, transparent)` }}
      >
        {domainIcon(row.entity_id)}
      </span>
      <span className="min-w-0 flex-1 text-left">
        <span className="block truncate text-[12.5px] font-medium text-foreground leading-tight">{row.name}</span>
        <span className="mono block truncate text-[10.5px] text-muted-foreground leading-tight mt-0.5">{row.entity_id}</span>
      </span>
      <span className="klar-graph-conf-dot" title={t[row.confidence]} style={{ background: color }} />
    </button>
  );
}

function RoomBentoCard({
  block,
  t,
  query,
  cursorId,
  dismissed,
  satellites,
  onInspect,
}: {
  block: RoomBlock;
  t: Messages;
  query: string;
  cursorId?: string;
  dismissed: string[];
  satellites: SatelliteView[];
  onInspect: (row: Assignment) => void;
}) {
  const openCount = block.rows.filter((row) => row.confidence !== "high" && !dismissed.includes(row.entity_id)).length;
  const roomSats = roomSatellites(block, satellites);
  const isWide = block.rows.length >= 6;

  return (
    <article
      className={`klar-graph-room-card ${roomSats.length > 0 ? "has-satellite" : ""} ${isWide ? "is-wide" : ""}`}
    >
      <header className="flex items-start justify-between gap-2 pb-2.5 border-b border-border/50">
        <div className="min-w-0 flex flex-col gap-1">
          <div className="flex items-center gap-2">
            <h3 className="m-0 text-sm font-semibold tracking-tight truncate">{block.name}</h3>
            {roomSats.length > 0 ? (
              <span className="inline-flex items-center gap-1 rounded-full bg-cyan-500/15 px-1.5 py-0.5 text-[10px] font-medium text-cyan-300 shrink-0">
                <RadioIcon className="size-2.5" aria-hidden="true" />
                {roomSats.length}
              </span>
            ) : null}
          </div>
          {roomSats.length > 0 ? (
            <div className="flex flex-wrap gap-1.5 mt-0.5">
              {roomSats.map((sat) => {
                const active = sat.state === "listening" || sat.state === "processing" || sat.state === "responding";
                return (
                  <span key={sat.entity_id} className={`klar-graph-sat-pill ${active ? "is-active" : ""}`}>
                    <RadioIcon className="size-3 shrink-0" aria-hidden="true" />
                    <span className="min-w-0 truncate">{sat.name}</span>
                    <span className="mono shrink-0 whitespace-nowrap text-[10px] opacity-85">{sat.state}</span>
                  </span>
                );
              })}
            </div>
          ) : null}
        </div>
        <div className="flex items-center gap-1.5 shrink-0">
          {openCount > 0 ? (
            <span className="mono rounded-full border border-amber-500/35 bg-amber-500/10 px-2 py-0.5 text-[10.5px] text-amber-300">
              {openCount} {t.open}
            </span>
          ) : null}
          <span className="mono rounded-full border border-border/70 bg-background/70 px-2 py-0.5 text-[10.5px] text-muted-foreground">
            {block.rows.length}
          </span>
        </div>
      </header>

      <div className={`klar-graph-chip-grid ${isWide ? "is-two-col" : ""}`}>
        {block.rows.map((row) => (
          <DeviceChip key={row.entity_id} row={row} t={t} query={query} cursorId={cursorId} onInspect={onInspect} />
        ))}
      </div>
    </article>
  );
}

export function GraphCanvas({
  tree,
  ui,
  t,
  query,
  cursorId,
  selectedArea = null,
  filterMode = "all",
  satellites = [],
  onInspect,
}: GraphCanvasProps) {
  const filterRoom = (block: RoomBlock): boolean => {
    if (selectedArea && block.area_id !== selectedArea) return false;
    if (filterMode === "satellite" && roomSatellites(block, satellites).length === 0) return false;
    if (
      filterMode === "open" &&
      !block.rows.some((r) => r.confidence !== "high" && !ui.dismissed.includes(r.entity_id))
    ) {
      return false;
    }
    return true;
  };

  // Sort rooms: satellite rooms first, then by device count descending for balanced bento packing.
  const sortRooms = (rooms: RoomBlock[]) =>
    [...rooms].filter(filterRoom).sort((a, b) => {
      const sa = roomSatellites(a, satellites).length > 0 ? 1 : 0;
      const sb = roomSatellites(b, satellites).length > 0 ? 1 : 0;
      if (sa !== sb) return sb - sa;
      return b.rows.length - a.rows.length;
    });

  const floorSections = tree.floors
    .map((f) => ({ ...f, rooms: sortRooms(f.rooms) }))
    .filter((f) => f.rooms.length > 0);
  const looseRooms = sortRooms(tree.loose);
  const showUnmapped =
    !selectedArea &&
    filterMode !== "satellite" &&
    tree.unmapped.length > 0 &&
    (filterMode !== "open" || tree.unmapped.some((r) => r.confidence !== "high" && !ui.dismissed.includes(r.entity_id)));

  const empty = floorSections.length === 0 && looseRooms.length === 0 && !showUnmapped;

  return (
    <div data-graph-canvas className="flex flex-col gap-5">
      {empty ? (
        <div className="card p-6 text-center text-sm text-muted-foreground">
          {t.graph === "Haus-Graph" ? "Keine passenden Räume oder Geräte." : "No matching rooms or devices."}
        </div>
      ) : null}

      {floorSections.map((floor) => (
        <section key={floor.floor_id} className="flex flex-col gap-3">
          <div className="flex items-center gap-2">
            <h2 className="m-0 text-xs font-semibold uppercase tracking-wider text-muted-foreground">{floor.name}</h2>
            <span className="h-px flex-1 bg-border/50" />
          </div>
          <div className="klar-graph-bento-grid">
            {floor.rooms.map((block) => (
              <RoomBentoCard
                key={block.area_id}
                block={block}
                t={t}
                query={query}
                cursorId={cursorId}
                dismissed={ui.dismissed}
                satellites={satellites}
                onInspect={onInspect}
              />
            ))}
          </div>
        </section>
      ))}

      {looseRooms.length > 0 ? (
        <section className="flex flex-col gap-3">
          {floorSections.length > 0 ? (
            <div className="flex items-center gap-2">
              <h2 className="m-0 text-xs font-semibold uppercase tracking-wider text-muted-foreground">{t.rooms}</h2>
              <span className="h-px flex-1 bg-border/50" />
            </div>
          ) : null}
          <div className="klar-graph-bento-grid">
            {looseRooms.map((block) => (
              <RoomBentoCard
                key={block.area_id}
                block={block}
                t={t}
                query={query}
                cursorId={cursorId}
                dismissed={ui.dismissed}
                satellites={satellites}
                onInspect={onInspect}
              />
            ))}
          </div>
        </section>
      ) : null}

      {showUnmapped ? (
        <section className="flex flex-col gap-3">
          <div className="flex items-center gap-2">
            <h2 className="m-0 text-xs font-semibold uppercase tracking-wider text-muted-foreground">{t.unmapped}</h2>
            <span className="h-px flex-1 bg-border/50" />
          </div>
          <div className="klar-graph-room-card">
            <div className="klar-graph-chip-grid is-two-col">
              {tree.unmapped.map((row) => (
                <DeviceChip key={row.entity_id} row={row} t={t} query={query} cursorId={cursorId} onInspect={onInspect} />
              ))}
            </div>
          </div>
        </section>
      ) : null}
    </div>
  );
}
