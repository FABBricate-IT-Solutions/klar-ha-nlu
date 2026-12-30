import { HouseIcon } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "../api";
import { voiceApi, type SatelliteView } from "../components/voice/voiceApi";
import type { Messages } from "../i18n";
import type { Assignment, Dashboard, UiState } from "../types";
import { GraphCanvas } from "./GraphCanvas";
import { GraphList } from "./GraphList";
import { flattenHouse, groupHouse, matchesAssignment } from "./graphModel";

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
  const searchRef = useRef<HTMLInputElement>(null);
  const uiRef = useRef(ui);
  uiRef.current = ui;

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
        <button type="button" className="secondary" onClick={() => onUi({ ...ui, graph: {} })}>
          {t.resetLayout}
        </button>
      </section>
      {subnav}
      <div className="house-split">
        <GraphCanvas
          tree={mapTree}
          ui={ui}
          t={t}
          query={query}
          cursorId={cursorId}
          satellites={satellites}
          onInspect={onInspect}
          onMove={moveNode}
        />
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
      </div>
    </div>
  );
}
