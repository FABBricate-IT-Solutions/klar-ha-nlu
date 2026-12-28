import {
  ArrowUpIcon,
  CompassIcon,
  Maximize2Icon,
  Minimize2Icon,
  ShieldCheckIcon,
  SparklesIcon,
  SquareIcon,
  Trash2Icon,
  XIcon,
  ZapIcon,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { api } from "../../api";
import type { Messages } from "../../i18n";
import type { LlmPublic, TrainerConsent, TrainerPageContext, TrainerValidateOut } from "../../types";
import { lotseFallbackChips, lotseQuickChips, lotseReplyChoices, unansweredAssistant } from "../LotseAnswer";
import type { ConsentDecision } from "./LotseConsentCard";
import { contextBadge, fillLotse, lotseCopy, shortModel, starterPrompts } from "./lotseCopy";
import {
  applyLotseEvent,
  chatHistory,
  makeLineId,
  readStoredThread,
  writeStoredThread,
  type LotseLine,
} from "./lotseProtocol";
import { askLotse, LOTSE_ASK_EVENT, LOTSE_PENDING_PROMPT_KEY } from "./lotseAsk";
import { mergeLotsePageContext } from "./lotsePageSnapshot";
import { LotseThread } from "./LotseThread";

export { askLotse, LOTSE_ASK_EVENT };

function isAbort(err: unknown): boolean {
  return err instanceof DOMException && err.name === "AbortError";
}

export function LotseDrawer({
  t,
  language,
  pageContext,
  leftoverCount = 0,
  active = true,
  wide = false,
  onToggleWide,
  onClose,
  onStatus,
}: {
  t: Messages;
  language?: string;
  pageContext?: TrainerPageContext;
  leftoverCount?: number;
  active?: boolean;
  wide?: boolean;
  onToggleWide?: () => void;
  onClose?: () => void;
  onStatus: (status: string) => void;
}) {
  const [endpoint, setEndpoint] = useState<LlmPublic | null>(null);
  const [endpointError, setEndpointError] = useState(false);
  const [draft, setDraft] = useState("");
  const [lines, setLines] = useState<LotseLine[]>(readStoredThread);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<TrainerValidateOut | null>(null);
  const [consent, setConsent] = useState<TrainerConsent | null>(null);
  const [yolo, setYolo] = useState(false);
  const [allowedTools, setAllowedTools] = useState<string[]>([]);
  const [serverChoices, setServerChoices] = useState<string[]>([]);
  const [consumedFor, setConsumedFor] = useState("");
  const endRef = useRef<HTMLDivElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const abortRef = useRef<AbortController | null>(null);
  const genRef = useRef(0);
  const sendingRef = useRef(false);
  const pendingPromptRef = useRef<string | null>(null);

  const copy = lotseCopy(language);

  useEffect(() => {
    writeStoredThread(lines);
  }, [lines]);

  const loadEndpoint = useCallback(() => {
    api.llmEndpoint()
      .then((next) => {
        setEndpoint(next);
        setEndpointError(false);
      })
      .catch(() => {
        setEndpointError(true);
      });
  }, []);

  useEffect(() => {
    loadEndpoint();
  }, [loadEndpoint]);

  useEffect(() => {
    if (active) loadEndpoint();
  }, [active, loadEndpoint]);

  useEffect(() => {
    return () => {
      abortRef.current?.abort();
    };
  }, []);

  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "end" });
  }, [lines, consent, busy, serverChoices]);

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(140, Math.max(44, el.scrollHeight))}px`;
  }, [draft]);

  const stop = () => {
    abortRef.current?.abort();
    abortRef.current = null;
    genRef.current += 1;
    sendingRef.current = false;
    setBusy(false);
    setLines((prev) => {
      const next = [...prev];
      const last = next[next.length - 1];
      if (last?.role === "assistant" && !last.content.trim()) next.pop();
      return next.map((row) =>
        row.role === "tool" && row.status === "running" ? { ...row, status: "done" as const } : row,
      );
    });
  };

  const resetThread = () => {
    abortRef.current?.abort();
    abortRef.current = null;
    genRef.current += 1;
    sendingRef.current = false;
    setLines([]);
    setConsent(null);
    setResult(null);
    setDraft("");
    setBusy(false);
    setServerChoices([]);
    setConsumedFor("");
    onStatus("");
  };

  const send = useCallback(async (text?: string) => {
    const message = (text ?? draft).trim();
    if (!message || busy || sendingRef.current) return;
    sendingRef.current = true;
    const openText = unansweredAssistant(lines);
    const open = lotseReplyChoices(openText);
    const offered = serverChoices.length > 0 ? serverChoices : open.length > 0 ? open : lotseFallbackChips(openText, t);
    setConsumedFor(offered.includes(message) ? openText : "");
    setServerChoices([]);
    setDraft("");
    const history = chatHistory(lines);
    const gen = genRef.current;
    abortRef.current?.abort();
    const abort = new AbortController();
    abortRef.current = abort;
    setLines((prev) => [
      ...prev.filter((row) => row.role !== "error"),
      { id: makeLineId("user"), role: "user", content: message },
      { id: makeLineId("asst"), role: "assistant", content: "" },
    ]);
    setBusy(true);
    setResult(null);
    setConsent(null);
    onStatus("");

    const pushError = (msg: string) => {
      setLines((prev) => {
        const tail = prev[prev.length - 1];
        const trimmed = tail?.role === "assistant" && !tail.content.trim() ? prev.slice(0, -1) : prev;
        return [...trimmed, { id: makeLineId("err"), role: "error", message: msg, retryPrompt: message }];
      });
      onStatus(msg);
    };

    try {
      await api.trainerChat(
        { message, layer: "all", language, history, context: mergeLotsePageContext(pageContext) },
        (event) => {
          applyLotseEvent(event, {
            setLines,
            setConsent,
            setSession: (nextYolo, nextAllowed) => {
              setYolo(nextYolo);
              setAllowedTools(nextAllowed);
            },
            setResult,
            setServerChoices,
            onError: pushError,
            onStatus,
            okLabel: t.trainerOk,
            failLabel: t.trainerFail,
            live: () => genRef.current === gen,
          });
        },
        abort.signal,
      );
    } catch (err) {
      if (isAbort(err) || genRef.current !== gen) return;
      if (err instanceof Error && err.message === "llm-unconfigured") {
        try {
          const next = await api.llmEndpoint();
          setEndpoint(next);
          setEndpointError(false);
          pushError(next.configured ? t.trainerFail : t.trainerNeedLlm);
        } catch {
          setEndpointError(true);
          pushError(t.trainerFail);
        }
      } else {
        pushError(err instanceof Error && err.message ? err.message : t.trainerFail);
      }
    } finally {
      if (genRef.current === gen) {
        sendingRef.current = false;
        setBusy(false);
      }
    }
  }, [busy, draft, language, lines, onStatus, pageContext, serverChoices, t]);

  useEffect(() => {
    const onAsk = (ev: Event) => {
      const prompt = (ev as CustomEvent<{ prompt?: string }>).detail?.prompt?.trim();
      if (!prompt) return;
      // Consume sessionStorage copy immediately so the active/busy effect never re-sends the same prompt.
      try {
        window.sessionStorage.removeItem(LOTSE_PENDING_PROMPT_KEY);
      } catch {
        /* ignore */
      }
      if (endpoint?.configured && !busy && !sendingRef.current) {
        void send(prompt);
      } else {
        pendingPromptRef.current = prompt;
      }
    };
    window.addEventListener(LOTSE_ASK_EVENT, onAsk);
    return () => window.removeEventListener(LOTSE_ASK_EVENT, onAsk);
  }, [busy, endpoint?.configured, send]);

  useEffect(() => {
    if (!active || !endpoint?.configured || busy || sendingRef.current) return;
    let queued = pendingPromptRef.current;
    pendingPromptRef.current = null;
    if (!queued) {
      try {
        queued = window.sessionStorage.getItem(LOTSE_PENDING_PROMPT_KEY);
        if (queued) window.sessionStorage.removeItem(LOTSE_PENDING_PROMPT_KEY);
      } catch {
        /* ignore */
      }
    }
    if (queued) void send(queued);
  }, [active, busy, endpoint?.configured, send]);

  const decide = async (decision: ConsentDecision) => {
    try {
      const out = await api.trainerConsent({ call_id: consent?.call_id, decision });
      setYolo(out.yolo);
      setAllowedTools(out.allowed ?? []);
      if (decision !== "ask_again") setConsent(null);
    } catch {
      onStatus(t.trainerFail);
    }
  };

  const prompts = starterPrompts(t, language, pageContext, leftoverCount);
  const chips = consent
    ? []
    : serverChoices.length > 0
      ? serverChoices
      : lotseQuickChips({ lines, busy, consent: false, consumedFor, t });
  const ctxLabel = contextBadge(pageContext, t);
  const viewActions = { onPrompt: (p: string) => void send(p), locale: language };

  if (!endpoint?.configured) {
    const waiting = !endpoint && !endpointError;
    const needLlm = Boolean(endpoint && !endpoint.configured && !endpointError);
    return (
      <section className="trainer" aria-label={t.trainer}>
        <header className="trainer-head">
          <div className="flex items-center gap-2 min-w-0">
            <span className="lotse-brand-icon"><SparklesIcon className="size-4" /></span>
            <div className="min-w-0">
              <p className="trainer-kicker">{t.trainer}</p>
              <p className="muted text-xs">{waiting ? t.trainerStreaming : needLlm ? t.trainerNeedLlm : t.trainerFail}</p>
            </div>
          </div>
          {onClose ? (
            <Button type="button" variant="ghost" size="icon-sm" aria-label={t.close} onClick={onClose}>
              <XIcon />
            </Button>
          ) : null}
        </header>
        {waiting ? null : (
          <div className="p-4 flex flex-col gap-3">
            {needLlm ? (
              <Button type="button" onClick={() => { window.location.hash = "#/settings/llm"; }}>
                {t.trainerOpenSettings}
              </Button>
            ) : (
              <Button type="button" onClick={() => loadEndpoint()}>{copy.retry}</Button>
            )}
          </div>
        )}
      </section>
    );
  }

  return (
    <section className="trainer" aria-label={t.trainer}>
      <header className="trainer-head">
        <div className="flex items-center gap-2.5 min-w-0">
          <span className="lotse-brand-icon"><SparklesIcon className="size-4" /></span>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <p className="trainer-kicker">{t.trainer}</p>
              <span className="chip trainer-model" title={endpoint.model || "LLM"}>{shortModel(endpoint.model)}</span>
            </div>
            {ctxLabel ? (
              <p className="lotse-context-pill" title={`${copy.contextLabel}: ${ctxLabel}`}>
                <CompassIcon className="size-3 shrink-0" />
                <span className="truncate">{ctxLabel}</span>
              </p>
            ) : (
              <p className="muted text-xs truncate">{t.trainerHint}</p>
            )}
          </div>
        </div>
        <div className="trainer-meta">
          {lines.length > 0 ? (
            <Button type="button" variant="ghost" size="icon-sm" title={t.trainerClear} aria-label={t.trainerClear} onClick={resetThread}>
              <Trash2Icon />
            </Button>
          ) : null}
          {onToggleWide ? (
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              className="hidden md:inline-flex"
              title={wide ? copy.narrow : copy.wide}
              aria-label={wide ? copy.narrow : copy.wide}
              onClick={onToggleWide}
            >
              {wide ? <Minimize2Icon /> : <Maximize2Icon />}
            </Button>
          ) : null}
          {onClose ? (
            <Button type="button" variant="ghost" size="icon-sm" title={t.close} aria-label={t.close} onClick={onClose}>
              <XIcon />
            </Button>
          ) : null}
        </div>
      </header>

      {(yolo || allowedTools.length > 0) ? (
        <div className="lotse-session-bar">
          {yolo ? (
            <button type="button" className="chip on lotse-chip-btn" onClick={() => void decide("ask_again")}>
              <ZapIcon className="size-3" />
              {t.trainerYolo} · {t.trainerAskAgain}
            </button>
          ) : (
            <button type="button" className="chip lotse-chip-btn" onClick={() => void decide("ask_again")}>
              <ShieldCheckIcon className="size-3" />
              {fillLotse(copy.allowedTools, { n: String(allowedTools.length) })} · {t.trainerAskAgain}
            </button>
          )}
        </div>
      ) : null}

      <LotseThread
        lines={lines}
        busy={busy}
        prompts={prompts}
        consent={consent}
        t={t}
        language={language}
        viewActions={viewActions}
        endRef={endRef}
        onSend={(p) => void send(p)}
        onDecide={(d) => void decide(d)}
      />

      {chips.length > 0 ? (
        <div className="trainer-quick">
          {chips.map((prompt) => (
            <button
              className="trainer-chip"
              disabled={busy}
              key={prompt}
              type="button"
              onClick={() => void send(prompt)}
            >
              {prompt}
            </button>
          ))}
        </div>
      ) : null}

      <form
        className="trainer-composer"
        onSubmit={(event) => {
          event.preventDefault();
          void send();
        }}
      >
        <label className="visually-hidden" htmlFor="trainer-draft">{t.trainerComposer}</label>
        <div className="lotse-composer-box">
          <textarea
            ref={textareaRef}
            id="trainer-draft"
            value={draft}
            disabled={busy && !consent}
            placeholder={t.trainerComposer}
            rows={1}
            onChange={(ev) => setDraft(ev.target.value)}
            onKeyDown={(ev) => {
              if (ev.key === "Enter" && !ev.shiftKey) {
                ev.preventDefault();
                void send();
              }
            }}
          />
          {busy && !consent ? (
            <Button type="button" size="icon-sm" variant="destructive" title={copy.stop} aria-label={copy.stop} onClick={stop}>
              <SquareIcon className="size-3.5 fill-current" />
            </Button>
          ) : (
            <Button
              type="submit"
              size="icon-sm"
              title={t.trainerSend}
              aria-label={t.trainerSend}
              disabled={(busy && !consent) || !draft.trim()}
            >
              <ArrowUpIcon className="size-4" />
            </Button>
          )}
        </div>
        <p className="lotse-composer-hint">{copy.composerHint}</p>
      </form>

      {result && !consent ? (
        <div className={`trainer-result${result.ok ? "" : " danger"}`}>
          <strong>{result.ok ? t.trainerOk : t.trainerFail}</strong>
          {result.errors.map((row) => (
            <p key={`${row.path}-${row.message}`}>{row.path}: {row.message}</p>
          ))}
          {result.warnings.map((row) => (
            <p className="muted" key={`w-${row.path}-${row.message}`}>{row.path}: {row.message}</p>
          ))}
          {result.regression && result.regression.changed > 0 ? (
            <div className="trainer-regression">
              <p>{t.regressionTrainerChanged.replace("{n}", String(result.regression.changed))}</p>
              <ul className="regression-sentences mono">
                {(result.regression.cases ?? []).map((row) => (
                  <li key={row.id}>{row.text}</li>
                ))}
              </ul>
            </div>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
