import { FlaskConicalIcon, PlayIcon, SparklesIcon, ZapIcon } from "lucide-react";
import { useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
import { api } from "../../api";
import { DecisionBadge } from "../DecisionBadge";
import { askLotse } from "../lotse/lotseAsk";
import { formatLatencyUs, telemetryCopy, totalTraceUs } from "./telemetryCopy";
import type { ParseResult } from "../../types";

export function HeroQuickTest({
  locale,
  parseLanguage,
  samples,
  onReplay,
}: {
  locale: string;
  parseLanguage: string;
  samples: string[];
  onReplay: (text: string) => void;
}) {
  const copy = telemetryCopy(locale);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<ParseResult | null>(null);
  const [testedText, setTestedText] = useState("");
  const [error, setError] = useState("");

  const run = async (sentence: string) => {
    const clean = sentence.trim();
    if (!clean) return;
    setText(clean);
    setTestedText(clean);
    setBusy(true);
    setError("");
    try {
      const out = await api.parse(clean, parseLanguage || locale || "en");
      setResult(out);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setResult(null);
    } finally {
      setBusy(false);
    }
  };

  const onSubmit = (ev: FormEvent) => {
    ev.preventDefault();
    void run(text);
  };

  const primaryIntent = result?.plan?.steps?.[0]?.intent ?? result?.candidates?.[0]?.plan?.steps?.[0]?.intent;
  const parseUs = totalTraceUs(result?.trace?.stages);

  return (
    <div className="klar-hero-tester">
      <form className="klar-hero-form" onSubmit={onSubmit}>
        <ZapIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
        <input
          type="text"
          className="klar-hero-input"
          value={text}
          onChange={(ev) => setText(ev.target.value)}
          placeholder={copy.heroTryPlaceholder}
          aria-label={copy.heroTryPlaceholder}
        />
        <Button type="submit" size="sm" disabled={busy || !text.trim()}>
          {copy.heroTryRun}
        </Button>
      </form>

      <div className="klar-hero-samples">
        {samples.map((sentence) => (
          <button
            key={sentence}
            type="button"
            className="klar-sample-pill"
            onClick={() => void run(sentence)}
          >
            <PlayIcon className="size-3 text-primary shrink-0" aria-hidden="true" />
            <span>{sentence}</span>
          </button>
        ))}
      </div>

      {error ? (
        <p className="text-xs text-destructive m-0" role="alert">{error}</p>
      ) : null}

      {result ? (
        <div className="klar-hero-result" data-band={result.decision.type} role="status">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2 min-w-0">
              <DecisionBadge decision={result.decision.type} />
              {primaryIntent ? <span className="chip intent">{primaryIntent.name}</span> : null}
              {primaryIntent?.slots?.slice(0, 3).map((slot) => (
                <span className="slot-chip chip" key={`${slot.name}-${slot.value}`}>
                  {slot.name}={slot.value}
                </span>
              ))}
              {result.policy_trace?.match?.id ? (
                <span className="chip">{result.policy_trace.match.id}</span>
              ) : null}
              <span className="mono text-[11px]">{formatLatencyUs(parseUs)}</span>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                className="klar-mini-btn"
                onClick={() => onReplay(testedText)}
              >
                <FlaskConicalIcon className="size-3.5" />
                {copy.quickOpenLab}
              </button>
              <button
                type="button"
                className="klar-mini-btn"
                onClick={() =>
                  askLotse(`"${testedText}" → ${result.decision.type}${result.speech ? ` (${result.speech})` : ""}`)}
              >
                <SparklesIcon className="size-3.5" />
                {copy.quickAskLotse}
              </button>
            </div>
          </div>
          {result.speech ? <p className="text-sm m-0 text-foreground">{result.speech}</p> : null}
        </div>
      ) : null}
    </div>
  );
}
