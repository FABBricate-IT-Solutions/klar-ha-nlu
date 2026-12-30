import { ClockIcon, HistoryIcon } from "lucide-react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import type { Settings } from "../types";

const RETENTION_PRESETS_HOURS = [1, 6, 24, 168, 720, 0] as const;

export function JournalRetentionCard({
  locale,
  settings,
  onSettings,
}: {
  locale: string;
  settings: Settings;
  onSettings: (next: Settings) => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const hours = settings.journal_retention_hours ?? 24;
  const maxTurns = settings.journal_max_turns ?? 200;

  const presetLabel = (h: number) => {
    if (h === 0) return de ? "Unbegrenzt" : "Unlimited";
    if (h < 24) return `${h} h`;
    const days = Math.round(h / 24);
    return de ? `${days} ${days === 1 ? "Tag" : "Tage"}` : `${days}d`;
  };

  return (
    <Card className="w-full klar-surface-card">
      <CardHeader className="pb-3">
        <CardTitle className="flex items-center gap-2">
          <HistoryIcon className="size-4 text-primary" aria-hidden="true" />
          {de ? "Gesprächsverlauf & Aufbewahrung" : "Conversation History & Retention"}
        </CardTitle>
        <CardDescription>
          {de
            ? "Automatisches Aufräumen für lokale Klar-Gespräche (beim Start, stündlich im Hintergrund und beim Speichern)."
            : "Automatic cleanup for local Klar conversations (on startup, hourly in the background, and on save)."}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <div className="klar-backup-pane">
          <Field>
            <FieldLabel htmlFor="klar-journal-retention-hours" className="inline-flex items-center gap-1.5">
              <ClockIcon className="size-3.5 text-primary" aria-hidden="true" />
              {de ? "Aufbewahrungsdauer (Stunden)" : "Retention duration (hours)"}
            </FieldLabel>
            <div className="flex flex-wrap items-center gap-2">
              <Input
                id="klar-journal-retention-hours"
                type="number"
                min={0}
                max={8760}
                className="w-28 mono"
                value={hours}
                onChange={(ev) => {
                  const val = Math.max(0, Math.min(8760, Math.trunc(Number(ev.target.value) || 0)));
                  onSettings({ ...settings, journal_retention_hours: val });
                }}
              />
              <div className="flex flex-wrap gap-1.5">
                {RETENTION_PRESETS_HOURS.map((p) => (
                  <button
                    key={p}
                    type="button"
                    onClick={() => onSettings({ ...settings, journal_retention_hours: p })}
                    className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                      hours === p
                        ? "border-primary/60 bg-primary/15 text-foreground"
                        : "border-border/70 bg-muted/20 text-muted-foreground hover:text-foreground"
                    }`}
                  >
                    {presetLabel(p)}
                  </button>
                ))}
              </div>
            </div>
            <FieldDescription className="text-xs">
              {de
                ? "0 = kein Zeitlimit (nur Begrenzung über max. Gespräche). Standard: 24 Stunden, max. 8760 (1 Jahr)."
                : "0 = no time limit (capped only by max turns). Default: 24 hours, max 8760 (1 year)."}
            </FieldDescription>
          </Field>
        </div>

        <div className="klar-backup-pane">
          <Field>
            <FieldLabel htmlFor="klar-journal-max-turns">
              {de ? "Maximal gespeicherte Gespräche" : "Maximum stored conversation turns"}
            </FieldLabel>
            <Input
              id="klar-journal-max-turns"
              type="number"
              min={0}
              max={5000}
              className="w-32 mono"
              value={maxTurns}
              onChange={(ev) => {
                const val = Math.max(0, Math.min(5000, Math.trunc(Number(ev.target.value) || 0)));
                onSettings({ ...settings, journal_max_turns: val });
              }}
            />
            <FieldDescription className="text-xs">
              {de
                ? "Älteste Einträge werden automatisch verworfen. 0 deaktiviert die lokale Gesprächsaufzeichnung. Standard: 200."
                : "Oldest entries are evicted automatically. 0 disables local conversation recording. Default: 200."}
            </FieldDescription>
          </Field>
        </div>
      </CardContent>
    </Card>
  );
}
