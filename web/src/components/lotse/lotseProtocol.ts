import type { Messages } from "../../i18n";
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
  "siempre",
  "sempre",
  "altijd",
  "zawsze",
  "всегда",
  "завжди",
  "her zaman",
  "常に",
  "始终",
  "始終",
  "항상",
  "دائما",
]);

// Canonical "yes / do it" replies across all 67 Klar language packs (ASCII-folded + native scripts).
const CONSENT_ALLOW_ONCE = new Set([
  // All 67 packs' answers.yes + natural confirmations
  "aam", "absolutely", "ano", "athe", "auf jeden fall", "avunu", "ayo", "bai",
  "bestaetigen", "bestatigen", "bestaetigt", "bestatigt", "bitte", "chai", "co",
  "confirm", "confirmed", "correct", "da", "daccord", "d'accord", "definitely",
  "do it", "do that", "einverstanden", "evet", "genau", "gern", "gerne",
  "go", "go ahead", "go for it", "ha", "haan", "hai", "haudu", "ho", "hyan",
  "ie", "igen", "in ordnung", "ja", "ja bitte", "ja gerne", "ja mach das",
  "jah", "jap", "jawohl", "jep", "jepp", "jo", "jup", "ki", "klar", "korrekt",
  "kylla", "kyllae", "mach", "mach das", "mach es", "mach nur", "mach schon",
  "na klar", "natuerlich", "naturlich", "ndiyo", "of course", "ok", "ok mach das",
  "okay", "okey", "oui", "passt", "please", "please do", "proceed", "richtig",
  "si", "sicher", "sim", "sure", "ta", "taip", "tak", "tamam", "tiim", "tu das",
  "tu es", "unbedingt", "weiter", "ya", "yeah", "yep", "yes", "yes do it",
  "yes please", "yup", "allow", "allow once", "approve", "erlauben",
  "einmal erlauben", "genehmigen", "uebernehmen", "ubernehmen",
  // Natural "do it" across major languages
  "fais-le", "fais le", "hazlo", "dale", "adelante", "fallo", "procedi", "vai",
  "doe het", "ga door", "faz isso", "pode fazer", "zrob to", "yap", "devam",
  "gor det", "gjor det", "tee se", "csinald", "udelej to", "urob to", "fa-o",
  "lakukan", "lam di",
  // Non-Latin scripts across all 67 packs
  "ναι", "οκ", "κανε το", "да", "ок", "так", "тиим", "сделай это", "зроби це",
  "այո", "אוקיי", "כן", "בצע", "باشه", "بله", "حسنا", "نعم", "موافق", "افعلها",
  "ٹھیک", "ہاں", "हा", "हाँ", "हो", "करो", "হ্যাঁ", "ਹਾਂ", "હા", "ஆம்",
  "అవును", "ಹೌದು", "അതെ", "โอเค", "ใช่", "ทำเลย", "კი", "はい", "オーケー",
  "やって", "実行", "好", "得", "行", "是", "确认", "执行", "確認", "執行",
  "네", "응", "예", "해줘", "진행해",
]);

// Canonical "no / cancel" replies across all 67 Klar language packs (ASCII-folded + native scripts).
const CONSENT_DENY = new Set([
  "abbrechen", "abbruch", "ablehnen", "abort", "annuler", "annuleren", "annulla",
  "anuleaza", "anuluj", "auf keinen fall", "avbryt", "batal", "besser nicht",
  "better not", "bitte nicht", "cancel", "cancela", "cancelar", "deny", "do not",
  "do not do it", "do not do that", "doch nicht", "dont", "don't", "dont do it",
  "dont do that", "ei", "ez", "hapana", "hayir", "huy", "iptal", "jetzt nicht",
  "khong", "lass es", "lieber nicht", "mach das nicht", "mach es nicht", "megse",
  "na", "nah", "nao", "ne", "ned", "nee", "nei", "nein", "nein danke", "nej",
  "nem", "net", "nicht", "nicht machen", "nid", "nie", "niemals", "nil", "nit",
  "no", "no thank you", "no thanks", "noe", "noed", "non", "nope", "not now",
  "nu", "please dont", "rather not", "reject", "stop", "stopp", "tidak",
  "tu das nicht", "tu es nicht", "zrus", "zrusit",
  // Non-Latin scripts across all 67 packs
  "οχι", "не", "ні", "нет", "отмена", "үгүи", "ոչ", "לא", "ביטול", "خیر", "لغو",
  "لا", "إلغاء", "نہیں", "नहीं", "नाही", "होइन", "না", "ਨਹੀਂ", "ના", "இல்லை",
  "కాదు", "ಇಲ್ಲ", "ഇല്ല", "ไม่", "ยกเลิก", "არა", "いいえ", "キャンセル", "中止",
  "否", "不", "取消", "唔係", "아니요", "아니", "취소",
]);

function normalizeConsentText(raw: string): string {
  return raw
    .trim()
    .replace(/^[.,!?;:„"“”‚'‘’«»()[\]—–\-。！？、，؛؟]+|[.,!?;:„"“”‚'‘’«»()[\]—–\-。！？、，؛؟]+$/g, "")
    .replace(/[,;،、]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

function foldConsentText(norm: string): string {
  return norm
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/ı/g, "i")
    .replace(/ß/g, "ss");
}

type ConsentLabels = Pick<
  Messages,
  "trainerYes" | "trainerNo" | "trainerAllow" | "trainerAllowOnce" | "trainerDeny" | "trainerNotNow"
>;

export function parseConsentReply(message: string, t?: ConsentLabels): ConsentDecision | null {
  const norm = normalizeConsentText(message);
  if (!norm) return null;
  const folded = foldConsentText(norm);
  const matchesLabel = (label?: string): boolean => {
    if (!label) return false;
    const ln = normalizeConsentText(label);
    return Boolean(ln) && (norm === ln || folded === foldConsentText(ln));
  };

  if (t) {
    if (matchesLabel(t.trainerYes) || matchesLabel(t.trainerAllowOnce)) return "allow_once";
    if (matchesLabel(t.trainerAllow)) return "allow";
    if (matchesLabel(t.trainerNo) || matchesLabel(t.trainerDeny) || matchesLabel(t.trainerNotNow)) return "deny";
  }

  if (CONSENT_ALLOW_ALWAYS.has(norm) || CONSENT_ALLOW_ALWAYS.has(folded)) return "allow";
  if (CONSENT_ALLOW_ONCE.has(norm) || CONSENT_ALLOW_ONCE.has(folded)) return "allow_once";
  if (CONSENT_DENY.has(norm) || CONSENT_DENY.has(folded)) return "deny";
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
