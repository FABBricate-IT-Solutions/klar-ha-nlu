import { Trash2Icon } from "lucide-react";
import { useMemo, useState } from "react";
import { toast } from "sonner";
import type { RetentionDeleteParams } from "../api";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

export type CleanupPreset =
  | "older_24h"
  | "older_7d"
  | "older_30d"
  | "last_1h"
  | "today"
  | "custom"
  | "all";

function localDatetimeValue(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function buildDeleteParams(
  preset: CleanupPreset,
  nowMs: number,
  fromInput: string,
  toInput: string,
): RetentionDeleteParams | null {
  switch (preset) {
    case "all":
      return { all: true };
    case "older_24h":
      return { older_than_hours: 24 };
    case "older_7d":
      return { older_than_hours: 168 };
    case "older_30d":
      return { older_than_hours: 720 };
    case "last_1h":
      return { from_ms: Math.max(0, nowMs - 3_600_000), to_ms: nowMs };
    case "today": {
      const start = new Date(nowMs);
      start.setHours(0, 0, 0, 0);
      return { from_ms: start.getTime(), to_ms: nowMs };
    }
    case "custom": {
      const fromMs = fromInput ? new Date(fromInput).getTime() : undefined;
      const toMs = toInput ? new Date(toInput).getTime() : undefined;
      const validFrom = typeof fromMs === "number" && Number.isFinite(fromMs) ? fromMs : undefined;
      const validTo = typeof toMs === "number" && Number.isFinite(toMs) ? toMs : undefined;
      if (validFrom === undefined && validTo === undefined) return null;
      if (validFrom !== undefined && validTo !== undefined && validFrom > validTo) return null;
      return { from_ms: validFrom, to_ms: validTo };
    }
    default: {
      const _never: never = preset;
      return _never;
    }
  }
}

export function countMatchingTimestamps(
  timestampsMs: number[],
  params: RetentionDeleteParams | null,
  nowMs: number,
): number {
  if (!params) return 0;
  if (params.all) return timestampsMs.length;
  const cutoff =
    typeof params.older_than_hours === "number" ? nowMs - params.older_than_hours * 3_600_000 : undefined;
  return timestampsMs.filter((ts) => {
    const ageOk = cutoff === undefined || ts < cutoff;
    const fromOk = params.from_ms === undefined || ts >= params.from_ms;
    const toOk = params.to_ms === undefined || ts <= params.to_ms;
    return ageOk && fromOk && toOk;
  }).length;
}

export function RetentionCleanupButton({
  locale,
  kind,
  timestampsMs,
  onDelete,
  onDeleted,
}: {
  locale: string;
  kind: "sessions" | "conversations";
  timestampsMs: number[];
  onDelete: (params: RetentionDeleteParams) => Promise<{ deleted: number; remaining: number }>;
  onDeleted: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [open, setOpen] = useState(false);
  const [preset, setPreset] = useState<CleanupPreset>("older_24h");
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [fromInput, setFromInput] = useState(() => localDatetimeValue(Date.now() - 24 * 3_600_000));
  const [toInput, setToInput] = useState(() => localDatetimeValue(Date.now()));
  const [busy, setBusy] = useState(false);

  const openDialog = () => {
    const now = Date.now();
    setNowMs(now);
    setFromInput(localDatetimeValue(now - 24 * 3_600_000));
    setToInput(localDatetimeValue(now));
    setOpen(true);
  };

  const params = useMemo(
    () => buildDeleteParams(preset, nowMs, fromInput, toInput),
    [preset, nowMs, fromInput, toInput],
  );
  const matched = useMemo(
    () => countMatchingTimestamps(timestampsMs, params, nowMs),
    [timestampsMs, params, nowMs],
  );

  const noun =
    kind === "sessions"
      ? de
        ? "Voice-Sessions"
        : "Voice sessions"
      : de
        ? "Gespräche"
        : "conversations";

  const presets: Array<{ id: CleanupPreset; label: string }> = [
    { id: "older_24h", label: de ? "Älter als 24 Stunden" : "Older than 24 hours" },
    { id: "older_7d", label: de ? "Älter als 7 Tage" : "Older than 7 days" },
    { id: "older_30d", label: de ? "Älter als 30 Tage" : "Older than 30 days" },
    { id: "last_1h", label: de ? "Letzte Stunde" : "Last hour" },
    { id: "today", label: de ? "Heute" : "Today" },
    { id: "custom", label: de ? "Benutzerdefinierter Zeitraum" : "Custom time range" },
    { id: "all", label: de ? `Alle ${noun} löschen` : `Delete all ${noun}` },
  ];

  const rangeInvalid = preset === "custom" && params === null;

  const confirm = async () => {
    const freshParams = buildDeleteParams(preset, Date.now(), fromInput, toInput);
    if (!freshParams) return;
    setBusy(true);
    try {
      const res = await onDelete(freshParams);
      toast.success(
        de
          ? `${res.deleted} ${noun} gelöscht (${res.remaining} verbleibend).`
          : `Deleted ${res.deleted} ${noun} (${res.remaining} remaining).`,
      );
      setOpen(false);
      onDeleted();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="sm"
        disabled={timestampsMs.length === 0}
        onClick={openDialog}
      >
        <Trash2Icon className="size-3.5" />
        {de ? "Aufräumen" : "Clean up"}
      </Button>

      <AlertDialog open={open} onOpenChange={setOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {de ? `${noun} aufräumen` : `Clean up ${noun}`}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {de
                ? "Wähle einen Zeitraum oder lösche alle gespeicherten Einträge unwiderruflich."
                : "Choose a time range or permanently delete all stored entries."}
            </AlertDialogDescription>
          </AlertDialogHeader>

          <div className="flex flex-col gap-3 py-1 text-xs">
            <div className="grid gap-1.5 sm:grid-cols-2">
              {presets.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setPreset(item.id)}
                  className={`rounded-lg border px-3 py-2 text-left text-xs font-medium transition ${
                    preset === item.id
                      ? item.id === "all"
                        ? "border-destructive/60 bg-destructive/15 text-destructive"
                        : "border-primary/60 bg-primary/15 text-foreground"
                      : "border-border/70 bg-muted/20 text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </div>

            {preset === "custom" ? (
              <div className="grid gap-2.5 sm:grid-cols-2">
                <label className="flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{de ? "Von" : "From"}</span>
                  <Input
                    type="datetime-local"
                    value={fromInput}
                    onChange={(e) => setFromInput(e.target.value)}
                  />
                </label>
                <label className="flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{de ? "Bis" : "To"}</span>
                  <Input
                    type="datetime-local"
                    value={toInput}
                    onChange={(e) => setToInput(e.target.value)}
                  />
                </label>
              </div>
            ) : null}

            <div className="rounded-lg border border-border/70 bg-muted/20 px-3 py-2 text-xs text-muted-foreground">
              {rangeInvalid
                ? de
                  ? "Bitte einen gültigen Zeitraum angeben (Von ≤ Bis)."
                  : "Please enter a valid range (From ≤ To)."
                : de
                  ? `${matched} von ${timestampsMs.length} geladenen Einträgen betroffen.`
                  : `${matched} of ${timestampsMs.length} loaded entries affected.`}
            </div>
          </div>

          <AlertDialogFooter>
            <AlertDialogCancel disabled={busy}>{de ? "Abbrechen" : "Cancel"}</AlertDialogCancel>
            <Button
              type="button"
              variant="destructive"
              disabled={busy || rangeInvalid || (preset !== "all" && matched === 0)}
              onClick={() => void confirm()}
            >
              <Trash2Icon className="size-3.5" />
              {busy
                ? de
                  ? "Lösche…"
                  : "Deleting…"
                : preset === "all"
                  ? de
                    ? "Alle löschen"
                    : "Delete all"
                  : de
                    ? `${matched} löschen`
                    : `Delete ${matched}`}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
