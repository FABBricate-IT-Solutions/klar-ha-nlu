import { RadioIcon } from "lucide-react";
import type { PointerEvent, ReactNode } from "react";
import type { SatelliteView } from "../components/voice/voiceApi";
import type { Messages } from "../i18n";
import type { Assignment, UiState } from "../types";
import { confidenceColor, type HouseTree, type RoomBlock } from "./graphModel";

function normMatch(s: string): string {
  return s.toLowerCase().replace(/[^a-z0-9äöüß]+/g, "");
}

function roomSatellites(block: RoomBlock, satellites: SatelliteView[]): SatelliteView[] {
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

type GraphCanvasProps = {
  tree: HouseTree;
  ui: UiState;
  t: Messages;
  query: string;
  cursorId?: string;
  satellites?: SatelliteView[];
  onInspect: (row: Assignment) => void;
  onMove: (entityId: string, x: number, y: number) => void;
};

function DeviceNode({
  row,
  t,
  room,
  query,
  cursorId,
  onInspect,
  onMove,
}: {
  row: Assignment;
  t: Messages;
  room: string;
  query: string;
  cursorId?: string;
  onInspect: (row: Assignment) => void;
  onMove: (entityId: string, x: number, y: number) => void;
}) {
  const match = !query.trim()
    || [row.name, row.entity_id, row.area || "", row.aliases.join(" "), t[row.confidence]].join(" ").toLowerCase().includes(query.trim().toLowerCase());
  const active = row.entity_id === cursorId;
  const drag = (ev: PointerEvent<HTMLDivElement>) => {
    const node = ev.currentTarget;
    const canvas = node.closest("[data-graph-canvas]");
    if (!(canvas instanceof HTMLElement)) return;
    ev.preventDefault();
    node.setPointerCapture(ev.pointerId);
    const canvasRect = canvas.getBoundingClientRect();
    const nodeRect = node.getBoundingClientRect();
    const originX = nodeRect.left - canvasRect.left + canvas.scrollLeft;
    const originY = nodeRect.top - canvasRect.top + canvas.scrollTop;
    const startX = ev.clientX;
    const startY = ev.clientY;
    let moved = false;
    const move = (next: globalThis.PointerEvent) => {
      const dx = next.clientX - startX;
      const dy = next.clientY - startY;
      if (!moved && dx * dx + dy * dy < 16) return;
      moved = true;
      onMove(row.entity_id, Math.max(8, originX + dx), Math.max(8, originY + dy));
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (!moved) onInspect(row);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div
      className="node house-device"
      role="button"
      tabIndex={0}
      data-entity={row.entity_id}
      aria-label={row.name}
      onPointerDown={drag}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onInspect(row);
        }
      }}
      style={{
        border: `1px solid ${active ? "var(--brand)" : confidenceColor(row.confidence)}`,
        opacity: match ? 1 : 0.38,
      }}
    >
      <span className="house-device-dot" aria-hidden="true" style={{ background: confidenceColor(row.confidence) }} />
      <div className="house-device-copy">
        <strong>{row.name}</strong>
        <span className="mono">{row.entity_id}</span>
        <p className="muted house-device-meta">
          {room}
          {row.tags.includes("preferred") ? ` · ${t.preferred}` : ""}
          {` · ${t[row.confidence]}`}
        </p>
      </div>
    </div>
  );
}

function RoomCluster({
  block,
  t,
  query,
  cursorId,
  placed,
  dismissed,
  satellites,
  onInspect,
  onMove,
}: {
  block: RoomBlock;
  t: Messages;
  query: string;
  cursorId?: string;
  placed: Set<string>;
  dismissed: string[];
  satellites: SatelliteView[];
  onInspect: (row: Assignment) => void;
  onMove: (entityId: string, x: number, y: number) => void;
}) {
  const clustered = block.rows.filter((row) => !placed.has(row.entity_id));
  const openCount = block.rows.filter((row) => row.confidence !== "high" && !dismissed.includes(row.entity_id)).length;
  const roomSats = roomSatellites(block, satellites);
  return (
    <article className={`card house-cluster ${roomSats.length > 0 ? "has-satellite" : ""}`}>
      <div className="flex items-center justify-between gap-2">
        <h3 className="m-0">{block.name}</h3>
        <span className="mono text-[11px] text-muted-foreground">
          {openCount > 0 ? `${openCount} ${t.open}` : `${block.rows.length}`}
        </span>
      </div>
      {roomSats.length > 0 ? (
        <div className="flex flex-wrap gap-1.5">
          {roomSats.map((sat) => {
            const active = sat.state === "listening" || sat.state === "processing" || sat.state === "responding";
            return (
              <span key={sat.entity_id} className={`klar-graph-sat-pill ${active ? "is-active" : ""}`}>
                <RadioIcon className="size-3 shrink-0" aria-hidden="true" />
                <span className="min-w-0 truncate">{sat.name}</span>
                <span className="mono shrink-0 whitespace-nowrap text-[10px] opacity-80">{sat.state}</span>
              </span>
            );
          })}
        </div>
      ) : null}
      <div className="house-devices">
        {clustered.map((row) => (
          <DeviceNode
            key={row.entity_id}
            row={row}
            t={t}
            room={block.name}
            query={query}
            cursorId={cursorId}
            onInspect={onInspect}
            onMove={onMove}
          />
        ))}
      </div>
    </article>
  );
}

function FloorSection({
  title,
  rooms,
  t,
  query,
  cursorId,
  placed,
  dismissed,
  satellites,
  onInspect,
  onMove,
}: {
  title: string;
  rooms: RoomBlock[];
  t: Messages;
  query: string;
  cursorId?: string;
  placed: Set<string>;
  dismissed: string[];
  satellites: SatelliteView[];
  onInspect: (row: Assignment) => void;
  onMove: (entityId: string, x: number, y: number) => void;
}) {
  return (
    <section className="house-floors">
      <h2>{title}</h2>
      <div className="house-rooms">
        {rooms.map((block) => (
          <RoomCluster
            key={block.area_id}
            block={block}
            t={t}
            query={query}
            cursorId={cursorId}
            placed={placed}
            dismissed={dismissed}
            satellites={satellites}
            onInspect={onInspect}
            onMove={onMove}
          />
        ))}
      </div>
    </section>
  );
}

export function GraphCanvas({ tree, ui, t, query, cursorId, satellites = [], onInspect, onMove }: GraphCanvasProps) {
  const placed = new Set(Object.keys(ui.graph));
  const overlay: { row: Assignment; x: number; y: number; room: string }[] = [];
  const walk = (rows: Assignment[], room: string) => {
    for (const row of rows) {
      const point = ui.graph[row.entity_id];
      if (point) overlay.push({ row, x: point.x, y: point.y, room });
    }
  };
  for (const floor of tree.floors) {
    for (const room of floor.rooms) walk(room.rows, room.name);
  }
  for (const room of tree.loose) walk(room.rows, room.name);
  walk(tree.unmapped, t.unmapped);
  const freeW = overlay.reduce((width, node) => Math.max(width, node.x + 220), 0);
  const freeH = overlay.reduce((height, node) => Math.max(height, node.y + 80), 0);

  let clusters: ReactNode = null;
  if (tree.floors.length > 0) {
    clusters = (
      <>
        {tree.floors.map((floor) => (
          <FloorSection
            key={floor.floor_id}
            title={floor.name}
            rooms={floor.rooms}
            t={t}
            query={query}
            cursorId={cursorId}
            placed={placed}
            dismissed={ui.dismissed}
            satellites={satellites}
            onInspect={onInspect}
            onMove={onMove}
          />
        ))}
        {tree.loose.length > 0 && (
          <FloorSection
            title={t.rooms}
            rooms={tree.loose}
            t={t}
            query={query}
            cursorId={cursorId}
            placed={placed}
            dismissed={ui.dismissed}
            satellites={satellites}
            onInspect={onInspect}
            onMove={onMove}
          />
        )}
      </>
    );
  } else {
    clusters = (
      <div className="house-rooms">
        {tree.loose.map((block) => (
          <RoomCluster
            key={block.area_id}
            block={block}
            t={t}
            query={query}
            cursorId={cursorId}
            placed={placed}
            dismissed={ui.dismissed}
            satellites={satellites}
            onInspect={onInspect}
            onMove={onMove}
          />
        ))}
      </div>
    );
  }

  return (
    <div
      data-graph-canvas
      className="card graph-canvas house-canvas"
      style={{ position: "relative" }}
    >
      <div className="house-floors" style={{ position: "relative", zIndex: 0 }}>
        {clusters}
        {tree.unmapped.length > 0 && (
          <section className="house-floors">
            <h3>{t.unmapped}</h3>
            <div className="house-devices">
              {tree.unmapped.filter((row) => !placed.has(row.entity_id)).map((row) => (
                <DeviceNode
                  key={row.entity_id}
                  row={row}
                  t={t}
                  room={t.unmapped}
                  query={query}
                  cursorId={cursorId}
                  onInspect={onInspect}
                  onMove={onMove}
                />
              ))}
            </div>
          </section>
        )}
      </div>
      {overlay.length > 0 && (
        <div
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            width: freeW,
            height: freeH,
            pointerEvents: "none",
            zIndex: 1,
          }}
        >
          {overlay.map(({ row, x, y, room }) => (
            <div key={row.entity_id} className="house-overlay-node" style={{ position: "absolute", left: x, top: y, pointerEvents: "auto" }}>
              <DeviceNode
                row={row}
                t={t}
                room={room}
                query={query}
                cursorId={cursorId}
                onInspect={onInspect}
                onMove={onMove}
              />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
