import { SearchIcon } from "lucide-react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { api } from "../api";
import { lotseCopy } from "../components/lotse/lotseCopy";
import { clearLotsePageSnapshot, publishLotsePageSnapshot } from "../components/lotse/lotsePageSnapshot";
import type { Messages } from "../i18n";
import type { Assignment, Dashboard } from "../types";

type RoomBlock = { area_id: string; name: string; rows: Assignment[] };
type FloorBlock = { floor_id: string; name: string; rooms: RoomBlock[] };

function domainOf(entityId: string): string {
  const dot = entityId.indexOf(".");
  return dot > 0 ? entityId.slice(0, dot) : "";
}

function floorOf(areaId: string, mapped: Record<string, string>, rooms: Dashboard["rooms"]): string {
  if (mapped[areaId]) return mapped[areaId];
  const extra = rooms.find((room) => room.area_id === areaId) as { floor_id?: string | null } | undefined;
  return extra?.floor_id || "";
}

function roomsFor(rows: Assignment[], data: Dashboard): RoomBlock[] {
  const buckets = new Map<string, Assignment[]>();
  for (const row of rows) {
    if (!row.area) continue;
    const list = buckets.get(row.area) || [];
    list.push(row);
    buckets.set(row.area, list);
  }
  const known = data.rooms
    .filter((room) => buckets.has(room.area_id))
    .map((room) => ({ area_id: room.area_id, name: room.name, rows: buckets.get(room.area_id) || [] }));
  const extras = [...buckets.entries()]
    .filter(([id]) => !data.rooms.some((room) => room.area_id === id))
    .map(([area_id, block]) => ({ area_id, name: area_id, rows: block }));
  return [...known, ...extras];
}

function groupByFloor(rows: Assignment[], data: Dashboard, mapped: Record<string, string>): {
  floors: FloorBlock[];
  loose: RoomBlock[];
  unmapped: Assignment[];
} {
  const unmapped = rows.filter((row) => !row.area);
  const roomBlocks = roomsFor(rows, data);
  const floors = data.floors ?? [];
  if (floors.length === 0) {
    return { floors: [], loose: roomBlocks, unmapped };
  }
  const byFloor = new Map<string, RoomBlock[]>();
  const loose: RoomBlock[] = [];
  for (const block of roomBlocks) {
    const id = floorOf(block.area_id, mapped, data.rooms);
    if (id && floors.some((floor) => floor.floor_id === id)) {
      const list = byFloor.get(id) || [];
      list.push(block);
      byFloor.set(id, list);
    } else {
      loose.push(block);
    }
  }
  return {
    floors: floors
      .map((floor) => ({ floor_id: floor.floor_id, name: floor.name || floor.floor_id, rooms: byFloor.get(floor.floor_id) || [] }))
      .filter((floor) => floor.rooms.length > 0),
    loose,
    unmapped,
  };
}

function DeviceButton({
  row,
  room,
  t,
  active,
  onInspect,
}: {
  row: Assignment;
  room: string;
  t: Messages;
  active: boolean;
  onInspect: (row: Assignment) => void;
}) {
  return (
    <button
      type="button"
      className="inbox-card"
      aria-current={active ? "true" : undefined}
      onClick={() => onInspect(row)}
      style={{
        width: "100%",
        minHeight: 44,
        textAlign: "start",
        color: "inherit",
        borderColor: active ? "var(--brand)" : undefined,
      }}
    >
      <div className="house-inbox-copy">
        <div className="flex items-center justify-between gap-2">
          <strong>{row.name}</strong>
          <span className={`chip shrink-0 conf-${row.confidence}`}>{t[row.confidence]}</span>
        </div>
        <div className="mono">{row.entity_id}</div>
        <p className="muted text-xs mt-1 mb-0">
          {room}
          {row.tags.includes("preferred") ? ` · ${t.preferred}` : ""}
        </p>
        {row.aliases.length > 0 && <p className="muted text-xs mt-1 mb-0 truncate">{row.aliases.join(", ")}</p>}
      </div>
    </button>
  );
}

function RoomSection({
  block,
  t,
  activeId,
  onInspect,
}: {
  block: RoomBlock;
  t: Messages;
  activeId?: string;
  onInspect: (row: Assignment) => void;
}) {
  return (
    <section className="grid gap-2 mt-4">
      <div className="flex items-center justify-between gap-2">
        <h3>{block.name}</h3>
        <span className="chip">{block.rows.length}</span>
      </div>
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {block.rows.map((row) => (
          <DeviceButton
            key={row.entity_id}
            row={row}
            room={block.name}
            t={t}
            active={row.entity_id === activeId}
            onInspect={onInspect}
          />
        ))}
      </div>
    </section>
  );
}

export function EntitiesPage({
  data,
  t,
  locale,
  onInspect,
  activeId,
  subnav,
}: {
  data: Dashboard;
  t: Messages;
  locale?: string;
  onInspect: (row: Assignment) => void;
  activeId?: string;
  subnav?: ReactNode;
}) {
  const [query, setQuery] = useState("");
  const [domain, setDomain] = useState("");
  const [areaFloor, setAreaFloor] = useState<Record<string, string>>({});
  const lCopy = lotseCopy(locale);

  const domains = useMemo(() => {
    const counts = new Map<string, number>();
    for (const row of data.assignment) {
      const d = domainOf(row.entity_id);
      if (d) counts.set(d, (counts.get(d) || 0) + 1);
    }
    return [...counts.entries()].sort((a, b) => b[1] - a[1]);
  }, [data.assignment]);

  const rows = useMemo(() => {
    const q = query.toLowerCase();
    return data.assignment.filter((row) => {
      if (domain && domainOf(row.entity_id) !== domain) return false;
      return [row.name, row.entity_id, row.area || "", row.aliases.join(" ")].join(" ").toLowerCase().includes(q);
    });
  }, [data, query, domain]);

  useEffect(() => {
    publishLotsePageSnapshot({
      tab: "house",
      subview: "entities",
      search: query.trim() || undefined,
      domain: domain || undefined,
      visible_entities: rows.slice(0, 12).map((r) => r.entity_id),
      visible_total: rows.length,
    });
  }, [query, domain, rows]);

  useEffect(() => () => clearLotsePageSnapshot("house", "entities"), []);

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

  const grouped = useMemo(() => groupByFloor(rows, data, areaFloor), [rows, data, areaFloor]);

  return (
    <div className="page">
      <section className="klar-settings-hero mb-5">
        <div className="flex flex-col gap-1.5 min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <SearchIcon className="size-4" />
            </span>
            <h1 className="m-0">{t.entities}</h1>
            <span className="chip mono text-xs">{rows.length} / {data.counts.assist}</span>
          </div>
          <p className="muted m-0 text-sm">{rows.length} / {data.counts.assist} {t.assistVisible}</p>
        </div>
      </section>
      {subnav}

      <div className="grid gap-3 mb-4">
        <div className="relative">
          <label htmlFor="klar-device-search" className="sr-only">{t.searchDevice}</label>
          <SearchIcon className="size-4 text-muted-foreground absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            id="klar-device-search"
            className="input-with-icon"
            value={query}
            placeholder={t.searchDevice}
            onChange={(ev) => setQuery(ev.target.value)}
            autoComplete="off"
          />
        </div>
        {domains.length > 1 ? (
          <div className="flex flex-wrap gap-1.5">
            <button type="button" className={`chip${domain === "" ? " on" : ""}`} onClick={() => setDomain("")}>
              {lCopy.allDomains} · {data.assignment.length}
            </button>
            {domains.map(([d, count]) => (
              <button
                key={d}
                type="button"
                className={`chip${domain === d ? " on" : ""}`}
                onClick={() => setDomain(domain === d ? "" : d)}
              >
                {d} · {count}
              </button>
            ))}
          </div>
        ) : null}
      </div>

      <div className="grid gap-3">
        {grouped.floors.map((floor) => (
          <section key={floor.floor_id} className="grid gap-1">
            <h2>{floor.name}</h2>
            {floor.rooms.map((block) => (
              <RoomSection key={block.area_id} block={block} t={t} activeId={activeId} onInspect={onInspect} />
            ))}
          </section>
        ))}
        {grouped.loose.map((block) => (
          <RoomSection key={block.area_id} block={block} t={t} activeId={activeId} onInspect={onInspect} />
        ))}
        {grouped.unmapped.length > 0 && (
          <section className="grid gap-2 mt-4">
            <div className="flex items-center justify-between gap-2">
              <h3>{t.unmapped}</h3>
              <span className="chip on">{grouped.unmapped.length}</span>
            </div>
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
              {grouped.unmapped.map((row) => (
                <DeviceButton
                  key={row.entity_id}
                  row={row}
                  room={t.unmapped}
                  t={t}
                  active={row.entity_id === activeId}
                  onInspect={onInspect}
                />
              ))}
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
