import type { TrainerChatEvent, TrainerConsent, TrainerTurn, TrainerValidateOut } from "../../types";
import { visibleLotseText } from "../LotseAnswer";
import type { ConsentDecision } from "./LotseConsentCard";

export type ToolStatus = "running" | "consent" | "done" | "error" | "denied";

const CONSENT_ALLOW_ALWAYS = new Set([
  "immer",
  "immer erlauben",
  "always",
  "always allow",
  "toujours",
]);

const CONSENT_ALLOW_ONCE = new Set([
  "ja",
  "jo",
  "jup",
  "jepp",
  "yes",
  "yep",
  "yup",
  "ok",
  "okay",
  "okey",
  "mach",
  "mach das",
  "tu das",
  "ja bitte",
  "ja mach das",
  "ok mach das",
  "bitte",
  "gerne",
  "klar",
  "passt",
  "einverstanden",
  "erlauben",
  "einmal erlauben",
  "genehmigen",
  "bestätigen",
  "übernehmen",
  "weiter",
  "go",
  "do it",
  "yes please",
  "yes do it",
  "allow",
  "allow once",
  "approve",
  "confirm",
  "sure",
  "proceed",
  "oui",
  "d'accord",
  "fais-le",
]);

const CONSENT_DENY = new Set([
  "nein",
  "ne",
  "nee",
  "nö",
  "no",
  "nope",
  "abbrechen",
  "abbruch",
  "ablehnen",
  "cancel",
  "deny",
  "stop",
  "stopp",
  "nicht",
  "lass es",
  "nicht machen",
  "non",
  "annuler",
  "reject",
]);

export function parseConsentReply(message: string): ConsentDecision | null {
  const norm = message
    .trim()
    .replace(/^[.,!?;:„"‚'()]+|[.,!?;:„"‚'()]+$/g, "")
    .replace(/,/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
  if (!norm) return null;
  if (CONSENT_ALLOW_ALWAYS.has(norm)) return "allow";
  if (CONSENT_ALLOW_ONCE.has(norm)) return "allow_once";
  if (CONSENT_DENY.has(norm)) return "deny";
  return null;
}

export type LotseLine =
  | { id: string; role: "user"; content: string }
  | { id: string; role: "assistant"; content: string }
  | { id: string; role: "error"; message: string; retryPrompt?: string }
  | { id: string; role: "tool"; callId?: string; name: string; args: string; result?: string; status: ToolStatus };

const THREAD_STORAGE_KEY = "klar-lotse-thread-v2";
const MAX_STORED_LINES = 60;
const MAX_HISTORY_TURNS = 16;

let nextLineId = 1;
export function makeLineId(prefix: string): string {
  nextLineId += 1;
  return `${prefix}-${Date.now().toString(36)}-${nextLineId}`;
}

export function readStoredThread(): LotseLine[] {
  try {
    const raw = window.sessionStorage.getItem(THREAD_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((row): row is LotseLine => Boolean(row && typeof row === "object" && "role" in row))
      .map((row) =>
        row.role === "tool" && (row.status === "running" || row.status === "consent")
          ? { ...row, status: "done" as const }
          : row,
      )
      .slice(-MAX_STORED_LINES);
  } catch {
    return [];
  }
}

export function writeStoredThread(lines: LotseLine[]): void {
  try {
    if (lines.length === 0) {
      window.sessionStorage.removeItem(THREAD_STORAGE_KEY);
      return;
    }
    window.sessionStorage.setItem(THREAD_STORAGE_KEY, JSON.stringify(lines.slice(-MAX_STORED_LINES)));
  } catch {
    /* ignore storage quota / private mode */
  }
}

export function chatHistory(lines: LotseLine[]): TrainerTurn[] {
  return lines
    .filter((line): line is Extract<LotseLine, { role: "user" | "assistant" }> =>
      (line.role === "user" || line.role === "assistant") && Boolean(line.content.trim()),
    )
    .map((line) => (line.role === "assistant" ? { role: line.role, content: visibleLotseText(line.content) } : { role: line.role, content: line.content }))
    .filter((line) => line.content.trim())
    .slice(-MAX_HISTORY_TURNS);
}

export function appendAssistantText(prev: LotseLine[], text: string): LotseLine[] {
  if (!text) return prev;
  const next = [...prev];
  const last = next[next.length - 1];
  if (last?.role === "assistant") {
    next[next.length - 1] = { ...last, content: last.content + text };
    return next;
  }
  return [...next, { id: makeLineId("asst"), role: "assistant", content: text }];
}

function normalizeForDedup(text: string): string {
  return visibleLotseText(text).replace(/\s+/g, " ").trim().toLowerCase();
}

export function finishAssistantText(prev: LotseLine[], text: string): LotseLine[] {
  const clean = text.trim();
  const next = [...prev];
  const last = next[next.length - 1];
  const normClean = clean ? normalizeForDedup(clean) : "";

  // Find index of the latest user turn so deduplication only scopes to the current assistant turn.
  let turnStart = 0;
  for (let i = next.length - 1; i >= 0; i -= 1) {
    if (next[i]?.role === "user") {
      turnStart = i + 1;
      break;
    }
  }

  if (last?.role === "assistant") {
    if (clean) {
      // If an earlier assistant bubble in this exact turn already has the identical text, drop the duplicate tail.
      const dupEarlier = next
        .slice(turnStart, -1)
        .some((row) => row.role === "assistant" && normalizeForDedup(row.content) === normClean);
      if (dupEarlier) {
        next.pop();
        return next;
      }
      next[next.length - 1] = { ...last, content: clean };
    } else if (!visibleLotseText(last.content)) {
      next.pop();
    } else {
      // Keep already-streamed visible text instead of wiping the bubble on an empty trailing `done`.
      next[next.length - 1] = { ...last, content: visibleLotseText(last.content) };
    }
    return next;
  }
  if (!clean) return prev;
  const dupEarlier = next
    .slice(turnStart)
    .some((row) => row.role === "assistant" && normalizeForDedup(row.content) === normClean);
  if (dupEarlier) return prev;
  return [...next, { id: makeLineId("asst"), role: "assistant", content: clean }];
}

export function parseToolStatus(result?: string): ToolStatus {
  if (!result) return "done";
  try {
    const parsed = JSON.parse(result) as Record<string, unknown>;
    if (parsed && typeof parsed === "object") {
      if (parsed.error === "denied") return "denied";
      if (typeof parsed.error === "string" && parsed.error) return "error";
      if (parsed.ok === false) return "error";
    }
  } catch {
    /* non-JSON text */
  }
  return "done";
}

export type LotseEventHandlers = {
  setLines: (fn: (prev: LotseLine[]) => LotseLine[]) => void;
  setConsent: (next: TrainerConsent | null) => void;
  setSession: (yolo: boolean, allowed: string[]) => void;
  setResult: (next: TrainerValidateOut | null) => void;
  setServerChoices: (choices: string[]) => void;
  onError: (message: string) => void;
  onStatus: (status: string) => void;
  okLabel: string;
  failLabel: string;
  live: () => boolean;
};

export function applyLotseEvent(event: TrainerChatEvent, h: LotseEventHandlers): void {
  if (!h.live()) return;
  switch (event.type) {
    case "delta":
      h.setLines((prev) => appendAssistantText(prev, event.text));
      return;
    case "choices":
      h.setServerChoices(Array.isArray(event.choices) ? event.choices.slice(0, 4) : []);
      return;
    case "consent":
      h.setConsent({
        call_id: event.call_id,
        tool: event.tool,
        summary: event.summary,
        validate: event.validate,
      });
      h.setResult(event.validate);
      h.setLines((prev) => {
        const next = [...prev];
        for (let i = next.length - 1; i >= 0; i -= 1) {
          const row = next[i];
          if (row?.role === "tool" && row.name === event.tool && row.result === undefined) {
            next[i] = { ...row, status: "consent" };
            return next;
          }
        }
        return next;
      });
      return;
    case "session":
      h.setSession(Boolean(event.yolo), Array.isArray(event.allowed) ? event.allowed : []);
      return;
    case "validate":
      h.setResult(event.value);
      h.onStatus(event.value.ok ? h.okLabel : h.failLabel);
      return;
    case "proposal":
      return;
    case "tool_call":
      h.setLines((prev) => {
        // Drop empty or marker-only trailing assistant placeholder so tool cards appear cleanly in sequence.
        const tail = prev[prev.length - 1];
        const trimmed = tail?.role === "assistant" && !visibleLotseText(tail.content) ? prev.slice(0, -1) : prev;
        return [
          ...trimmed,
          { id: makeLineId("tool"), role: "tool", callId: event.id, name: event.name, args: event.arguments, status: "running" },
        ];
      });
      return;
    case "tool": {
      const result = event.text ?? undefined;
      const status = parseToolStatus(result);
      if (status === "done" && typeof event.tool === "string" && event.tool.startsWith("apply_")) {
        window.dispatchEvent(new CustomEvent("klar-lotse-applied", { detail: { tool: event.tool } }));
      }
      h.setLines((prev) => {
        const next = [...prev];
        for (let i = next.length - 1; i >= 0; i -= 1) {
          const row = next[i];
          if (row?.role === "tool" && row.name === event.tool && row.result === undefined) {
            next[i] = { ...row, result, status };
            return next;
          }
        }
        return [...next, { id: makeLineId("tool"), role: "tool", name: event.tool, args: "", result, status }];
      });
      return;
    }
    case "done":
      h.setLines((prev) => finishAssistantText(prev, event.text));
      return;
    case "error":
      h.onError(event.message || h.failLabel);
      return;
    default: {
      const _never: never = event;
      return _never;
    }
  }
}
