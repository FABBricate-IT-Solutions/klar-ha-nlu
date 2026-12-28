import {
  AlertTriangleIcon,
  CheckCircle2Icon,
  ChevronDownIcon,
  ChevronRightIcon,
  Loader2Icon,
  ShieldAlertIcon,
  WrenchIcon,
  XCircleIcon,
} from "lucide-react";
import { useState } from "react";
import type { Messages } from "../../i18n";
import { lotseCopy, toolTitle } from "./lotseCopy";
import type { ToolStatus } from "./lotseProtocol";
import { inferLotseView, LotseView, parseLotseViewKind, type LotseViewActions } from "./LotseView";

function asRecord(raw: string | undefined): Record<string, unknown> {
  if (!raw?.trim()) return {};
  try {
    const value = JSON.parse(raw) as unknown;
    return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

function summaryBadge(name: string, parsed: Record<string, unknown>, status: ToolStatus, locale?: string): string {
  const copy = lotseCopy(locale);
  if (status === "running") return copy.running;
  if (status === "consent") return copy.awaitingConsent;
  if (status === "denied") return copy.denied;
  if (status === "error") return copy.errorPrefix;
  if (name === "list_gaps" && typeof parsed.total === "number") return String(parsed.total);
  if (name === "count_house" && typeof parsed.entities === "number") return String(parsed.entities);
  if (name === "get_health") {
    if (typeof parsed.leftover === "number") return `${parsed.leftover}`;
    if (parsed.house && typeof parsed.house === "object") {
      const leftover = (parsed.house as Record<string, unknown>).leftover;
      if (typeof leftover === "number") return `${leftover}`;
    }
  }
  if (name === "try_sentence" && typeof parsed.decision === "string") return parsed.decision;
  if (name === "list_turns" && typeof parsed.total_matched === "number") return String(parsed.total_matched);
  if (Array.isArray(parsed.turns)) return String(parsed.turns.length);
  if (Array.isArray(parsed.matchers)) return String(parsed.matchers.length);
  if (Array.isArray(parsed.policies)) return String(parsed.policies.length);
  if (Array.isArray(parsed.areas)) return String(parsed.areas.length);
  if (Array.isArray(parsed.phrases)) return String(parsed.phrases.length);
  if (parsed.ok === true) return "OK";
  return "";
}

function StatusIcon({ status }: { status: ToolStatus }) {
  switch (status) {
    case "running":
      return <Loader2Icon className="size-3.5 animate-spin text-primary shrink-0" />;
    case "consent":
      return <ShieldAlertIcon className="size-3.5 shrink-0" style={{ color: "var(--medium)" }} />;
    case "error":
      return <AlertTriangleIcon className="size-3.5 text-destructive shrink-0" />;
    case "denied":
      return <XCircleIcon className="size-3.5 text-muted-foreground shrink-0" />;
    case "done":
      return <CheckCircle2Icon className="size-3.5 shrink-0" style={{ color: "var(--high)" }} />;
    default: {
      const _never: never = status;
      return _never;
    }
  }
}

export function LotseToolCard({
  name,
  args,
  result,
  status = "done",
  defaultOpen,
  t,
  actions,
}: {
  name: string;
  args: string;
  result?: string;
  status?: ToolStatus;
  defaultOpen?: boolean;
  t: Messages;
  actions?: LotseViewActions;
}) {
  const copy = lotseCopy(actions?.locale);
  const parsedArgs = asRecord(args);
  const parsed = asRecord(result);
  const kind = parseLotseViewKind(typeof parsed.view === "string" ? parsed.view : "") ?? inferLotseView(name);
  const hasPayload = Object.keys(parsed).length > 0;
  const isRichDefault = kind === "health" || kind === "path" || kind === "gaps" || kind === "entity" || kind === "write" || status === "error";
  const [open, setOpen] = useState(defaultOpen ?? isRichDefault);

  const title = toolTitle(name, copy);
  const subtitle = parsedArgs.q
    ? String(parsedArgs.q)
    : parsedArgs.text
      ? String(parsedArgs.text)
      : parsedArgs.entity_id
        ? String(parsedArgs.entity_id)
        : "";
  const badge = summaryBadge(name, parsed, status, actions?.locale);
  const errorMessage = typeof parsed.error === "string" ? parsed.error : "";

  return (
    <article className={`lotse-tool-card lotse-tool-${status}`}>
      <button
        type="button"
        className="lotse-tool-head"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
      >
        <span className="lotse-tool-left">
          <StatusIcon status={status} />
          <WrenchIcon className="size-3 text-muted-foreground shrink-0" />
          <span className="lotse-tool-title">{title}</span>
          {subtitle ? <span className="lotse-tool-sub mono">{subtitle}</span> : null}
        </span>
        <span className="lotse-tool-right">
          {badge ? <span className={`lotse-tool-pill lotse-pill-${status}`}>{badge}</span> : null}
          {open ? <ChevronDownIcon className="size-3.5 text-muted-foreground" /> : <ChevronRightIcon className="size-3.5 text-muted-foreground" />}
        </span>
      </button>
      {open ? (
        <div className="lotse-tool-body">
          {errorMessage && status !== "denied" ? (
            <div className="lotse-tool-error">
              <AlertTriangleIcon className="size-3.5 shrink-0" />
              <span>{errorMessage}</span>
            </div>
          ) : null}
          {hasPayload || Object.keys(parsedArgs).length > 0 ? (
            <LotseView spec={{ kind, payload: hasPayload ? parsed : parsedArgs }} t={t} actions={actions} embedded />
          ) : status === "running" ? (
            <p className="muted text-xs">{copy.running}</p>
          ) : null}
        </div>
      ) : null}
    </article>
  );
}
