import { ShieldAlertIcon, ShieldCheckIcon, SparklesIcon } from "lucide-react";
import { Input } from "@/components/ui/input";
import { dictionaries, type Messages } from "../../i18n";

/**
 * Visual dual-zone speaker score spectrum clearly showing what
 * `Fremdstimmen-Schwellwert` (excise foreign voices below) and
 * `Erkennungs-Schwellwert` (accept speaker above) control.
 */
export function VoiceThresholdSlider({
  recValue,
  otherValue,
  recLabel,
  otherLabel,
  msg,
  de,
  onRecChange,
  onOtherChange,
}: {
  recValue: number;
  otherValue: number;
  recLabel: string;
  otherLabel: string;
  msg?: Messages;
  de: boolean;
  onRecChange: (v: number) => void;
  onOtherChange: (v: number) => void;
}) {
  const m = msg ?? (de ? dictionaries.de : dictionaries.en);
  const rawOther = Number.isFinite(otherValue) ? otherValue : 0.29;
  const rawRec = Number.isFinite(recValue) ? recValue : 0.5;
  const safeOther = Math.max(0.05, Math.min(0.85, Number(rawOther.toFixed(2))));
  const safeRec = Math.max(0.1, Math.min(0.95, Number(rawRec.toFixed(2))));
  const otherPct = Math.round(safeOther * 100);
  const recPct = Math.round(safeRec * 100);
  const lowEnd = Math.min(otherPct, recPct);
  const midWidth = Math.max(0, recPct - lowEnd);
  const highWidth = Math.max(0, 100 - recPct);

  return (
    <div className="flex flex-col gap-3 rounded-xl border border-border/70 bg-gradient-to-b from-muted/20 to-background/60 p-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs font-semibold text-foreground flex items-center gap-1.5">
          <SparklesIcon className="size-3.5 text-primary" />
          {m.voiceThresholdZones}
        </span>
        <span className="mono text-[10px] text-muted-foreground">
          {de
            ? `< ${otherPct}% abschneiden · ${lowEnd}–${recPct}% Grenzbereich · ≥ ${recPct}% erkannt`
            : `< ${otherPct}% drop · ${lowEnd}–${recPct}% gray zone · ≥ ${recPct}% matched`}
        </span>
      </div>

      {/* Live 3-zone similarity bar with position markers */}
      <div className="relative pt-1 pb-2">
        <div className="flex h-3 w-full overflow-hidden rounded-full border border-border/60 bg-background/80">
          <div
            className="bg-rose-500/75 transition-all"
            style={{ width: `${lowEnd}%` }}
            title={de ? `Fremdstimme (< ${otherPct}%)` : `Other voice (< ${otherPct}%)`}
          />
          <div
            className="bg-amber-400/70 transition-all"
            style={{ width: `${midWidth}%` }}
            title={de ? `Grenzbereich (${lowEnd}%–${recPct}%)` : `Uncertain zone (${lowEnd}%–${recPct}%)`}
          />
          <div
            className="bg-emerald-500/80 transition-all"
            style={{ width: `${highWidth}%` }}
            title={de ? `Sicher erkannt (≥ ${recPct}%)` : `Confirmed speaker (≥ ${recPct}%)`}
          />
        </div>
        <div className="mt-2 grid grid-cols-3 gap-2 text-[10px] leading-tight">
          <div className="flex items-start gap-1 text-rose-300/90">
            <ShieldAlertIcon className="size-3 shrink-0 mt-0.5" />
            <span>
              <strong>{m.voiceThresholdForeign}</strong> ({`< ${otherPct}%`}):{" "}
              {de ? "TV/Hintergrund wird herausgeschnitten" : "TV/background speech excised"}
            </span>
          </div>
          <div className="text-amber-300/90 text-center">
            <strong>{m.voiceThresholdGray}</strong> ({lowEnd}–{recPct}%):{" "}
            {de ? "nur bei klarem Abstand / Rückfragen" : "short follow-ups if margin clear"}
          </div>
          <div className="flex items-start justify-end gap-1 text-emerald-300/90 text-right">
            <span>
              <strong>{m.voiceThresholdMatched}</strong> (≥ {recPct}%):{" "}
              {de ? "Person sicher identifiziert" : "speaker verified"}
            </span>
            <ShieldCheckIcon className="size-3 shrink-0 mt-0.5" />
          </div>
        </div>
      </div>

      {/* Synchronized precision sliders */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <div className="voice-field flex flex-col gap-1.5 rounded-lg border border-emerald-500/25 bg-emerald-500/5 p-2.5">
          <div className="flex items-center justify-between gap-2">
            <label htmlFor="voice-engine-rec-thr" className="text-foreground font-medium text-xs">
              {recLabel}
            </label>
            <div className="flex items-center gap-1.5">
              <span className="mono text-[11px] text-emerald-300 font-semibold">≥ {recPct}%</span>
              <Input
                id="voice-engine-rec-thr"
                type="number"
                step="0.01"
                min="0.1"
                max="0.95"
                className="h-7 w-20 px-2 text-xs mono"
                value={safeRec}
                onChange={(e) => {
                  const n = Number(e.target.value);
                  if (Number.isFinite(n)) onRecChange(Math.max(0.1, Math.min(0.95, Math.round(n * 100) / 100)));
                }}
              />
            </div>
          </div>
          <input
            type="range"
            aria-label={recLabel}
            min={0.1}
            max={0.95}
            step={0.01}
            value={safeRec}
            onChange={(e) => onRecChange(Math.round(Number(e.target.value) * 100) / 100)}
          />
          <span className="text-[10px] text-muted-foreground">
            {de
              ? "Niedriger = erkennt dich auch leise/weit weg · Höher = prüft strenger"
              : "Lower = easier match from far away · Higher = stricter verification"}
          </span>
        </div>

        <div className="voice-field flex flex-col gap-1.5 rounded-lg border border-rose-500/25 bg-rose-500/5 p-2.5">
          <div className="flex items-center justify-between gap-2">
            <label htmlFor="voice-engine-other-thr" className="text-foreground font-medium text-xs">
              {otherLabel}
            </label>
            <div className="flex items-center gap-1.5">
              <span className="mono text-[11px] text-rose-300 font-semibold">&lt; {otherPct}%</span>
              <Input
                id="voice-engine-other-thr"
                type="number"
                step="0.01"
                min="0.05"
                max="0.85"
                className="h-7 w-20 px-2 text-xs mono"
                value={safeOther}
                onChange={(e) => {
                  const n = Number(e.target.value);
                  if (Number.isFinite(n)) onOtherChange(Math.max(0.05, Math.min(0.85, Math.round(n * 100) / 100)));
                }}
              />
            </div>
          </div>
          <input
            type="range"
            aria-label={otherLabel}
            min={0.05}
            max={0.85}
            step={0.01}
            value={safeOther}
            onChange={(e) => onOtherChange(Math.round(Number(e.target.value) * 100) / 100)}
          />
          <span className="text-[10px] text-muted-foreground">
            {de
              ? "Sprachabschnitte unter diesem Wert werden als Fremdstimme entfernt"
              : "Audio segments below this score are stripped as foreign speakers"}
          </span>
        </div>
      </div>
    </div>
  );
}
