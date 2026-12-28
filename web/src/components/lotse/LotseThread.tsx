import { AlertTriangleIcon, RotateCcwIcon, SparklesIcon } from "lucide-react";
import type { RefObject } from "react";
import { Button } from "@/components/ui/button";
import type { Messages } from "../../i18n";
import type { TrainerConsent } from "../../types";
import { LotseAnswer } from "../LotseAnswer";
import { LotseConsentCard, type ConsentDecision } from "./LotseConsentCard";
import { lotseCopy } from "./lotseCopy";
import type { LotseLine } from "./lotseProtocol";
import { LotseToolCard } from "./LotseToolCard";
import type { LotseViewActions } from "./LotseView";

export function LotseThread({
  lines,
  busy,
  prompts,
  consent,
  t,
  language,
  viewActions,
  endRef,
  onSend,
  onDecide,
}: {
  lines: LotseLine[];
  busy: boolean;
  prompts: string[];
  consent: TrainerConsent | null;
  t: Messages;
  language?: string;
  viewActions: LotseViewActions;
  endRef: RefObject<HTMLDivElement | null>;
  onSend: (prompt: string) => void;
  onDecide: (decision: ConsentDecision) => void;
}) {
  const copy = lotseCopy(language);
  return (
    <div className="trainer-thread">
      {lines.length === 0 && !busy ? (
        <div className="trainer-empty">
          <div className="lotse-empty-badge"><SparklesIcon className="size-5" /></div>
          <p className="font-medium text-sm">{t.trainerEmpty}</p>
          <p className="muted text-xs">{t.trainerEmptyHint}</p>
          <div className="trainer-prompts">
            {prompts.map((prompt) => (
              <button className="trainer-chip lotse-starter" type="button" key={prompt} onClick={() => onSend(prompt)}>
                <SparklesIcon className="size-3.5 shrink-0 text-primary" />
                <span>{prompt}</span>
              </button>
            ))}
          </div>
        </div>
      ) : null}

      {lines.map((line, index) => {
        switch (line.role) {
          case "tool":
            return (
              <article className="trainer-line tool" key={line.id}>
                <LotseToolCard
                  name={line.name}
                  args={line.args}
                  result={line.result}
                  status={line.status}
                  t={t}
                  actions={viewActions}
                />
              </article>
            );
          case "error":
            return (
              <article className="lotse-error-line" key={line.id}>
                <div className="flex items-start gap-2">
                  <AlertTriangleIcon className="size-4 text-destructive shrink-0 mt-0.5" />
                  <p className="text-xs leading-relaxed">{line.message}</p>
                </div>
                {line.retryPrompt ? (
                  <Button type="button" size="xs" variant="outline" onClick={() => onSend(line.retryPrompt || "")}>
                    <RotateCcwIcon data-icon="inline-start" />
                    {copy.retry}
                  </Button>
                ) : null}
              </article>
            );
          case "assistant": {
            const streaming = busy && index === lines.length - 1 && !line.content;
            return (
              <article className="trainer-line assistant" key={line.id}>
                <span className="trainer-role">{t.trainer}</span>
                <div className="trainer-bubble">
                  {line.content ? (
                    <LotseAnswer text={line.content} t={t} actions={viewActions} />
                  ) : streaming ? (
                    <span className="lotse-typing" aria-label={t.trainerStreaming}>
                      <span /><span /><span />
                    </span>
                  ) : null}
                </div>
              </article>
            );
          }
          case "user":
            return (
              <article className="trainer-line user" key={line.id}>
                <span className="trainer-role">{t.trainerYou}</span>
                <p className="trainer-bubble">{line.content}</p>
              </article>
            );
          default: {
            const _never: never = line;
            return _never;
          }
        }
      })}

      {consent ? (
        <LotseConsentCard consent={consent} t={t} locale={language} onDecide={onDecide} />
      ) : null}
      <div ref={endRef} />
    </div>
  );
}
