import { RotateCcwIcon, SparklesIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { api } from "../api";
import { fillLotse, lotseCopy } from "../components/lotse/lotseCopy";
import { askLotse } from "../components/lotse/lotseAsk";
import { inboxReason, type Messages } from "../i18n";
import { toastSaveFailed } from "../saveToast";
import type { Assignment, Dashboard, UiState } from "../types";

export function CalibratePage({
  data,
  ui,
  t,
  locale,
  onUi,
  onRefresh,
  onInspect,
  onApply,
  subnav,
}: {
  data: Dashboard;
  ui: UiState;
  t: Messages;
  locale?: string;
  onUi: (ui: UiState) => void;
  onRefresh: () => void;
  onInspect: (row: Assignment) => void;
  onApply: () => void;
  subnav?: ReactNode;
}) {
  const lCopy = lotseCopy(locale);
  const allOpen = data.assignment.filter((row) => row.confidence !== "high");
  const inbox = allOpen.filter((row) => !ui.dismissed.includes(row.entity_id));
  const hiddenCount = allOpen.length - inbox.length;

  const accept = async (row: Assignment, area = row.suggested_area?.area_id || "") => {
    try {
      await api.tagEntity({ entity_id: row.entity_id, aliases: row.aliases, preferred: row.tags.includes("preferred"), area });
    } catch (err) {
      toastSaveFailed(t, err);
      return;
    }
    if (area && area === (row.area || "")) {
      onUi({ ...ui, dismissed: [...new Set([...ui.dismissed, row.entity_id])] });
    }
    onRefresh();
  };
  const dismiss = (row: Assignment) => {
    onUi({ ...ui, dismissed: [...new Set([...ui.dismissed, row.entity_id])] });
    onRefresh();
  };
  const restoreDismissed = () => {
    const openIds = new Set(allOpen.map((row) => row.entity_id));
    onUi({ ...ui, dismissed: ui.dismissed.filter((id) => !openIds.has(id)) });
  };

  return (
    <div className="page">
      <section className="klar-settings-hero mb-5">
        <div className="flex flex-col gap-1.5 min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <SparklesIcon className="size-4" />
            </span>
            <h1 className="m-0">{t.calibrate}</h1>
            <span className="chip mono text-xs">{inbox.length ? `${inbox.length} ${t.open}` : t.noGaps}</span>
          </div>
          <p className="muted m-0 text-sm">{t.mappingHint}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          {allOpen.length > 0 ? (
            <Button variant="outline" size="sm" type="button" onClick={() => askLotse(t.trainerPromptGaps)}>
              <SparklesIcon data-icon="inline-start" className="size-3.5" />
              {lCopy.askLotse}
            </Button>
          ) : null}
          {inbox.some((row) => (row.suggested_area?.score || 0) >= 3) && (
            <Button type="button" size="sm" onClick={onApply}>{t.applyAll}</Button>
          )}
        </div>
      </section>
      {subnav}

      {hiddenCount > 0 ? (
        <Card className="mb-4">
          <CardContent className="flex flex-wrap items-center justify-between gap-3 py-3">
            <p className="muted m-0 text-sm">
              {fillLotse(lCopy.dismissedHidden, { n: String(hiddenCount) })}
            </p>
            <Button variant="outline" size="sm" type="button" onClick={restoreDismissed}>
              <RotateCcwIcon data-icon="inline-start" className="size-3.5" />
              {lCopy.restoreDismissed}
            </Button>
          </CardContent>
        </Card>
      ) : null}

      <section className="grid">
        {inbox.length === 0 && (
          <Card className="border-primary/50">
            <CardContent className="py-5">
              <h2>{t.noGaps}</h2>
            </CardContent>
          </Card>
        )}
        {inbox.map((row) => (
          <article className="inbox-card" key={row.entity_id}>
            <div className="house-inbox-copy">
              <div className="row">
                <h2>{row.name}</h2>
                <span className={`chip conf-${row.confidence}`}>{t[row.confidence]}</span>
              </div>
              <p className="mono">{row.entity_id}</p>
              <p className="muted">{row.reasons.map((reason) => inboxReason(reason, t)).join(", ")}</p>
              {row.suggested_area && (
                <div className="speech-box tabular">
                  <strong>{row.suggested_area.name}</strong>
                  <span className="muted"> · {t.score} {row.suggested_area.score}</span>
                  {row.suggested_area.reasons.length > 0 ? (
                    <p className="caption">{row.suggested_area.reasons.map((reason) => inboxReason(reason, t)).join(", ")}</p>
                  ) : null}
                </div>
              )}
            </div>
            <div className="house-actions">
              {row.suggested_area && (
                <Button type="button" size="sm" onClick={() => void accept(row)}>{t.accept}</Button>
              )}
              <label className="sr-only" htmlFor={`map-room-${row.entity_id}`}>{t.room}</label>
              <select
                id={`map-room-${row.entity_id}`}
                aria-label={t.room}
                value={row.area || ""}
                onChange={(ev) => ev.target.value && void accept(row, ev.target.value)}
              >
                <option value="">{t.otherRoom}</option>
                {data.rooms.map((room) => <option value={room.area_id} key={room.area_id}>{room.name}</option>)}
              </select>
              <div className="flex flex-wrap gap-1.5">
                <Button variant="ghost" size="sm" type="button" onClick={() => dismiss(row)}>{t.dismiss}</Button>
                <Button variant="ghost" size="sm" type="button" onClick={() => onInspect(row)}>{t.entities}</Button>
              </div>
            </div>
          </article>
        ))}
      </section>
    </div>
  );
}
