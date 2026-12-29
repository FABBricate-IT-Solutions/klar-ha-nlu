import { ArrowUpRightIcon, SparklesIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Kpi } from "../common";
import { DecisionBadge } from "../DecisionBadge";
import type { Messages } from "../../i18n";
import { fillLotse, lotseCopy } from "./lotseCopy";

export type LotseViewActions = {
  onPrompt?: (prompt: string) => void;
  locale?: string;
};

export function asRows(value: unknown): Record<string, unknown>[] {
  return Array.isArray(value)
    ? value.filter((row): row is Record<string, unknown> => Boolean(row) && typeof row === "object")
    : [];
}

export function asStrings(value: unknown): string[] {
  return Array.isArray(value) ? value.map((row) => String(row)) : [];
}

export function textOf(row: Record<string, unknown>, key: string): string {
  const value = row[key];
  return value == null ? "" : String(value);
}

export function asRecord(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
}

export function flagOn(value: unknown): boolean {
  return value === true;
}

export function openEntity(entityId: string): void {
  if (!entityId) return;
  window.location.hash = `#/house/devices/${encodeURIComponent(entityId)}`;
}

export function openLabWith(sentence: string): void {
  if (!sentence) return;
  try {
    window.sessionStorage.setItem("klar-lab-prefill", sentence);
  } catch {
    /* ignore */
  }
  window.location.hash = "#/lab/parse";
}

export function Panel({ title, right, children }: { title?: string; right?: ReactNode; children: ReactNode }) {
  return (
    <Card size="sm" className="lotse-view-card">
      {title ? (
        <CardHeader className="lotse-view-head">
          <CardTitle className="text-sm">{title}</CardTitle>
          {right}
        </CardHeader>
      ) : null}
      <CardContent className="grid gap-2.5">{children}</CardContent>
    </Card>
  );
}

export function Chips({ items, hot }: { items: string[]; hot?: boolean }) {
  if (items.length === 0) return <p className="muted">—</p>;
  return (
    <div className="flex flex-wrap gap-1.5">
      {items.map((item) => (
        <span className={hot ? "chip on" : "chip"} key={item}>{item}</span>
      ))}
    </div>
  );
}

export function Flag({ on, label }: { on: boolean; label: string }) {
  return <span className={on ? "chip on" : "chip"}>{label}</span>;
}

export function Rows({
  rows,
  primary,
  secondary,
  linkEntityKey,
}: {
  rows: Record<string, unknown>[];
  primary: string;
  secondary?: string;
  linkEntityKey?: string;
}) {
  if (rows.length === 0) return <p className="muted">—</p>;
  return (
    <ul className="trainer-card-list">
      {rows.slice(0, 14).map((row, index) => {
        const entityId = linkEntityKey ? textOf(row, linkEntityKey) : "";
        return (
          <li className="list-row" key={`${textOf(row, primary)}-${index}`}>
            <span className="min-w-0 truncate">{textOf(row, primary)}</span>
            <div className="flex items-center gap-1.5 shrink-0">
              {secondary && textOf(row, secondary) ? (
                <code className="mono text-xs">{textOf(row, secondary)}</code>
              ) : null}
              {entityId ? (
                <button
                  type="button"
                  className="lotse-row-link"
                  title={entityId}
                  onClick={() => openEntity(entityId)}
                >
                  <ArrowUpRightIcon className="size-3.5" />
                </button>
              ) : null}
            </div>
          </li>
        );
      })}
    </ul>
  );
}

export function GapRows({
  rows,
  total,
  missingArea,
  weakName,
  t,
  actions,
}: {
  rows: Record<string, unknown>[];
  total: number;
  missingArea: number;
  weakName: number;
  t: Messages;
  actions?: LotseViewActions;
}) {
  const copy = lotseCopy(actions?.locale);
  if (rows.length === 0) return <p className="muted">—</p>;
  return (
    <>
      {(missingArea > 0 || weakName > 0 || total > rows.length) ? (
        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          {missingArea > 0 ? <span className="chip on">{copy.missingArea}: {missingArea}</span> : null}
          {weakName > 0 ? <span className="chip">{copy.weakName}: {weakName}</span> : null}
          {total > rows.length ? (
            <span className="muted ml-auto">
              {fillLotse(copy.showingCount, { shown: String(rows.length), total: String(total) })}
            </span>
          ) : null}
        </div>
      ) : null}
      <ul className="trainer-card-list">
        {rows.slice(0, 14).map((row, index) => {
          const id = textOf(row, "entity_id");
          const name = textOf(row, "name") || id;
          const reason = textOf(row, "reason");
          const suggested = textOf(row, "suggested_name");
          const area = textOf(row, "area");
          return (
            <li className="list-row" key={`${id}-${index}`}>
              <div className="min-w-0">
                <button type="button" className="lotse-entity-btn" onClick={() => openEntity(id)}>
                  <span>{name}</span>
                  <ArrowUpRightIcon className="size-3 shrink-0 opacity-60" />
                </button>
                <p className="mono text-xs text-muted-foreground truncate">{id}</p>
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                {reason === "missing_area" ? <span className="chip">{copy.missingArea}</span> : null}
                {reason === "weak_name" ? <span className="chip">{copy.weakName}</span> : null}
                {suggested && actions?.onPrompt ? (
                  <button
                    type="button"
                    className="chip on lotse-chip-btn"
                    onClick={() => actions.onPrompt?.(`${name} (${id}) → ${suggested}`)}
                  >
                    <SparklesIcon className="size-3" />
                    {fillLotse(copy.suggestAssign, { room: suggested })}
                  </button>
                ) : suggested ? (
                  <span className="chip on">{suggested}</span>
                ) : area ? (
                  <span className="chip">{area}</span>
                ) : (
                  <span className="chip">{t.unmapped}</span>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </>
  );
}

export function HealthView({
  payload,
  t,
  locale,
  hideTitle = false,
}: {
  payload: Record<string, unknown>;
  t: Messages;
  locale?: string;
  hideTitle?: boolean;
}) {
  const copy = lotseCopy(locale);
  // Backend get_health emits flat fields (entities, areas, leftover, journal_total, ...);
  // keep nested fallbacks (house/sync/wyoming/llm/journal) for backwards compatibility.
  const house = asRecord(payload.house);
  const sync = asRecord(payload.sync);
  const wyoming = asRecord(payload.wyoming);
  const llm = asRecord(payload.llm);
  const journal = asRecord(payload.journal);
  const journalDecisions = asRecord(payload.journal_decisions);

  const leftover = Number(payload.leftover ?? house.leftover ?? 0);
  const entities = Number(payload.entities ?? house.entities ?? 0);
  const assistExposed = payload.assist_exposed != null ? Number(payload.assist_exposed) : null;
  const areas = Number(payload.areas ?? house.areas ?? 0);
  const journalTotal = Number(payload.journal_total ?? journal.total ?? 0);
  const homeSource = textOf(payload, "home_source");
  const syncOnline = flagOn(sync.connected) || (Boolean(homeSource) && homeSource !== "none" && homeSource !== "empty");
  const wyomingOnline = flagOn(payload.wyoming_listening) || flagOn(wyoming.active);
  const llmOnline = flagOn(payload.llm_configured) || flagOn(llm.configured);
  const llmModel = textOf(payload, "llm_model") || textOf(llm, "model");
  const overlayStatus = textOf(payload, "overlay_status");
  const jExecute = Number(journalDecisions.execute ?? journal.execute ?? 0);
  const jConfirm = Number(journalDecisions.confirm ?? journal.confirm ?? 0);
  const jClarify = Number(journalDecisions.clarify ?? journal.clarify ?? 0);
  const jReject = Number(journalDecisions.reject ?? journal.reject ?? 0);
  const jChat = Number(journalDecisions.chat ?? journal.chat ?? 0);
  const jExternal = Number(journalDecisions["chat-data-external"] ?? journal["chat-data-external"] ?? 0);

  return (
    <Panel title={hideTitle ? undefined : copy.healthTitle}>
      <div className="grid grid-cols-2 gap-2">
        <Kpi value={String(leftover)} label={t.coverageOpen} hot={leftover > 0} />
        <Kpi
          value={assistExposed != null ? `${entities} (${assistExposed} Assist)` : String(entities)}
          label={t.houseDevices}
        />
        <Kpi value={String(areas)} label={t.rooms} />
        <Kpi value={String(journalTotal)} label={t.conversations} />
      </div>
      <div className="flex flex-wrap gap-1.5">
        <Flag on={syncOnline} label={`${copy.healthSync}: ${syncOnline ? (homeSource || copy.online) : copy.offline}`} />
        <Flag on={wyomingOnline} label={`${copy.healthWyoming}: ${wyomingOnline ? copy.online : copy.offline}`} />
        <Flag on={llmOnline} label={`${copy.healthLlm}: ${llmModel || (llmOnline ? copy.online : copy.offline)}`} />
        {textOf(payload, "overlay_version") ? (
          <span className="chip">{copy.healthOverlay} v{textOf(payload, "overlay_version")}</span>
        ) : overlayStatus ? (
          <span className="chip">{copy.healthOverlay}: {overlayStatus}</span>
        ) : null}
      </div>
      {journalTotal > 0 ? (
        <div className="flex flex-wrap gap-1.5">
          {jExecute > 0 ? <DecisionBadge decision="execute" label={`execute · ${jExecute}`} /> : null}
          {jConfirm > 0 ? <DecisionBadge decision="confirm" label={`confirm · ${jConfirm}`} /> : null}
          {jClarify > 0 ? <DecisionBadge decision="clarify" label={`clarify · ${jClarify}`} /> : null}
          {jReject > 0 ? <DecisionBadge decision="reject" label={`reject · ${jReject}`} /> : null}
          {jChat > 0 ? <DecisionBadge decision="chat" label={`chat · ${jChat}`} /> : null}
          {jExternal > 0 ? <DecisionBadge decision="chat-data-external" label={`chat-data-external · ${jExternal}`} /> : null}
        </div>
      ) : null}
    </Panel>
  );
}

export function MatcherRows({ rows }: { rows: Record<string, unknown>[] }) {
  if (rows.length === 0) return <p className="muted">—</p>;
  return (
    <ul className="trainer-card-list">
      {rows.slice(0, 14).map((row, index) => (
        <li className="list-row" key={`${textOf(row, "id")}-${index}`}>
          <span className="mono text-xs truncate">{textOf(row, "id")}</span>
          <Flag on={flagOn(row.enabled)} label={textOf(row, "precedence") || (flagOn(row.enabled) ? "on" : "off")} />
        </li>
      ))}
    </ul>
  );
}
