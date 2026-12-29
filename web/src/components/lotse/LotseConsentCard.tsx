import { AlertTriangleIcon, CheckIcon, ShieldAlertIcon, XIcon, ZapIcon } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import type { Messages } from "../../i18n";
import type { TrainerConsent } from "../../types";
import { DecisionBadge } from "../DecisionBadge";
import { fillLotse, lotseCopy, toolTitle } from "./lotseCopy";

export type ConsentDecision = "allow_once" | "allow" | "yolo" | "deny" | "ask_again";

export function LotseConsentCard({
  consent,
  t,
  locale,
  onDecide,
}: {
  consent: TrainerConsent;
  t: Messages;
  locale?: string;
  onDecide: (decision: ConsentDecision) => void;
}) {
  const [confirmYolo, setConfirmYolo] = useState(false);
  const copy = lotseCopy(locale);
  const val = consent.validate;

  return (
    <section className="lotse-consent" aria-label={t.trainerPermit}>
      <header className="lotse-consent-head">
        <ShieldAlertIcon className="size-4 text-primary shrink-0" />
        <div className="min-w-0">
          <p className="trainer-kicker">{t.trainerPermit}</p>
          <p className="text-sm font-medium">{toolTitle(consent.tool, copy)}</p>
        </div>
        <code className="mono text-xs text-muted-foreground ml-auto">{consent.tool}</code>
      </header>

      <p className="lotse-consent-summary">{consent.summary}</p>

      {val ? (
        <div className={`lotse-consent-validate${val.ok ? "" : " is-fail"}`}>
          {val.errors.length > 0 ? (
            <ul className="grid gap-1 text-xs text-destructive">
              {val.errors.map((row) => (
                <li key={`${row.path}-${row.message}`}>
                  <AlertTriangleIcon className="inline size-3 mr-1" />
                  <span className="mono">{row.path}</span>: {row.message}
                </li>
              ))}
            </ul>
          ) : null}
          {val.warnings.length > 0 ? (
            <ul className="grid gap-1 text-xs text-muted-foreground">
              {val.warnings.map((row) => (
                <li key={`w-${row.path}-${row.message}`}>
                  <span className="mono">{row.path}</span>: {row.message}
                </li>
              ))}
            </ul>
          ) : null}
          {val.dry_run.length > 0 ? (
            <div className="grid gap-1.5">
              {val.dry_run.map((row) => (
                <div className="lotse-dryrun-row" key={row.text}>
                  <span className="mono text-xs truncate">{row.text}</span>
                  <DecisionBadge decision={row.decision} />
                </div>
              ))}
            </div>
          ) : null}
          {val.regression && val.regression.changed > 0 ? (
            <div className="trainer-regression">
              <p className="text-xs font-medium">
                {t.regressionTrainerChanged.replace("{n}", String(val.regression.changed))}
              </p>
              <ul className="regression-sentences mono text-xs">
                {(val.regression.cases ?? []).map((row) => (
                  <li key={row.id}>{row.text}</li>
                ))}
              </ul>
            </div>
          ) : null}
        </div>
      ) : null}

      {confirmYolo ? (
        <div className="lotse-yolo-confirm">
          <p className="text-xs">{t.trainerYoloConfirm}</p>
          <div className="flex flex-wrap gap-2">
            <Button type="button" size="sm" variant="destructive" onClick={() => onDecide("yolo")}>
              <ZapIcon data-icon="inline-start" />
              {copy.yoloConfirmAction}
            </Button>
            <Button type="button" size="sm" variant="outline" onClick={() => setConfirmYolo(false)}>
              {copy.yoloCancelAction}
            </Button>
          </div>
        </div>
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" onClick={() => onDecide("allow")}>
            <CheckIcon data-icon="inline-start" />
            {t.trainerAllow}
          </Button>
          <Button type="button" size="sm" variant="secondary" onClick={() => onDecide("allow_once")}>
            {t.trainerAllowOnce}
          </Button>
          <Button type="button" size="sm" variant="outline" onClick={() => onDecide("deny")}>
            <XIcon data-icon="inline-start" />
            {t.trainerDeny}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            className="text-destructive hover:text-destructive ml-auto"
            onClick={() => setConfirmYolo(true)}
          >
            <ZapIcon data-icon="inline-start" />
            {t.trainerYolo}
          </Button>
        </div>
      )}
      {!confirmYolo ? (
        <p className="text-xs text-muted-foreground m-0">
          {fillLotse(t.trainerApprovalHint, { yes: t.trainerYes.toLowerCase(), no: t.trainerNo.toLowerCase() })}
        </p>
      ) : null}
    </section>
  );
}
