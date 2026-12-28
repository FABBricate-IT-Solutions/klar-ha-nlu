import { fill, type Messages } from "../i18n";
import type { EvaluateOut } from "../types";
import { PolicyPath, type PolicyLane } from "./PolicyPath";

export function PolicyEvaluatorCard({
  t,
  utterance,
  onUtteranceChange,
  onEvaluate,
  canPreview,
  previewBusy,
  previewHits,
  onPreview,
  evalOut,
  onSelectLane,
}: {
  t: Messages;
  utterance: string;
  onUtteranceChange: (next: string) => void;
  onEvaluate: () => void;
  canPreview: boolean;
  previewBusy: boolean;
  previewHits: { matched: number; scanned: number; with_text: number } | null;
  onPreview: () => void;
  evalOut: EvaluateOut | null;
  onSelectLane: (lane: PolicyLane, id?: string) => void;
}) {
  return (
    <div className="card policy-evaluate" id="klar-policy-eval">
      <h2>{t.evaluator}</h2>
      <p className="muted">{t.evaluatorHint}</p>
      <div className="row">
        <input value={utterance} onChange={(ev) => onUtteranceChange(ev.target.value)} placeholder={t.command} />
        <button className="primary" type="button" onClick={onEvaluate}>{t.analyze}</button>
      </div>
      <div className="row" style={{ marginTop: 12 }}>
        <button className="secondary" type="button" disabled={!canPreview || previewBusy} onClick={onPreview}>
          {t.previewRuleTurns}
        </button>
      </div>
      {previewHits ? (
        <p className="muted" style={{ marginTop: 8 }} role="status">
          {fill(t.previewRuleTurnsResult, {
            n: String(previewHits.matched),
            total: String(previewHits.scanned),
            text: String(previewHits.with_text),
          })}
        </p>
      ) : null}
      <div className="policy-evaluate-path">
        <PolicyPath t={t} trace={evalOut?.outcome.policy_trace} onSelect={onSelectLane} />
      </div>
      {evalOut?.warnings?.length ? <p className="muted">{t.matchDisableWarning}</p> : null}
      {evalOut ? <p className="muted" style={{ marginTop: 12 }}>{evalOut.speech_variant || evalOut.outcome.speech}</p> : null}
    </div>
  );
}
