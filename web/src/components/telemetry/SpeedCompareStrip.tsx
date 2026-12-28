import { CpuIcon, ZapIcon } from "lucide-react";
import { formatLatencyUs, telemetryCopy } from "./telemetryCopy";
import type { LatencySummary, LlmWindow } from "../../types";

export function SpeedCompareStrip({
  latency,
  llm,
  locale,
}: {
  latency?: LatencySummary;
  llm?: LlmWindow;
  locale: string;
}) {
  const copy = telemetryCopy(locale);
  const nluUs = latency?.samples ? Math.max(latency.p50_us, 1) : 0;
  const llmMs = llm?.p50_ms ?? 0;

  if (!llm || llm.calls === 0) {
    return (
      <div className="klar-pure-banner">
        <CpuIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
        <div className="min-w-0">
          <p className="text-sm font-medium m-0">{copy.pureNluActive}</p>
          <p className="text-xs text-muted-foreground m-0">{copy.pureNluCaption}</p>
        </div>
      </div>
    );
  }

  if (nluUs === 0 || llmMs <= 0) return null;

  const llmUs = llmMs * 1000;
  const ratio = Math.max(1, Math.round(llmUs / nluUs));
  const nluWidth = Math.max(3, Math.min(100, Math.round((nluUs / llmUs) * 100)));

  return (
    <div className="klar-speed-compare">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="klar-kicker flex items-center gap-1.5">
          <ZapIcon className="size-3.5 text-primary" />
          {copy.speedRatio.replace("{x}", String(ratio))}
        </span>
      </div>
      <div className="grid gap-2 mt-2">
        <div className="klar-speed-row">
          <div className="flex items-center justify-between text-xs">
            <span>{copy.nluLocalLabel}</span>
            <span className="mono">{formatLatencyUs(nluUs)}</span>
          </div>
          <div className="klar-speed-track">
            <span className="klar-speed-fill is-nlu" style={{ width: `${nluWidth}%` }} />
          </div>
        </div>
        <div className="klar-speed-row">
          <div className="flex items-center justify-between text-xs">
            <span>{copy.llmVoiceLabel}</span>
            <span className="mono">{llmMs} ms</span>
          </div>
          <div className="klar-speed-track">
            <span className="klar-speed-fill is-llm" style={{ width: "100%" }} />
          </div>
        </div>
      </div>
    </div>
  );
}
