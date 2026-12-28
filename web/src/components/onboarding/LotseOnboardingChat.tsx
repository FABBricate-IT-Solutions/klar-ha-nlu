import { useEffect, useRef, useState, type FormEvent } from "react";
import { api } from "../../api";
import type {
  OnboardingChoice,
  OnboardingHomeSummary,
  OnboardingPatch,
  TrainerTurn,
} from "../../types";
import {
  describeOnboardingPatch,
  isPatchEmpty,
  onboardingCopy,
  stepSlug,
} from "./onboardingCopy";

type ChatMessage = {
  id: number;
  role: "lotse" | "user";
  text: string;
  engine?: "rust" | "ai";
  applied?: string[];
};

export type LotseOnboardingChatProps = {
  open: boolean;
  step: number;
  locale: string;
  llmReady: boolean;
  onApplyPatch: (patch: OnboardingPatch, nextStep: number, complete: boolean) => void;
};

export function LotseOnboardingChat({
  open,
  step,
  locale,
  llmReady,
  onApplyPatch,
}: LotseOnboardingChatProps) {
  const copy = onboardingCopy(locale);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [choices, setChoices] = useState<OnboardingChoice[]>([]);
  const [home, setHome] = useState<OnboardingHomeSummary | null>(null);
  const [serverDual, setServerDual] = useState(false);
  const [aiMode, setAiMode] = useState(true);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);

  const nextId = useRef(1);
  const lastStepRef = useRef<number | null>(null);
  const logRef = useRef<HTMLDivElement>(null);
  const abortRef = useRef<AbortController | null>(null);

  const dualCapable = llmReady || serverDual;
  const dualActive = dualCapable && aiMode;

  useEffect(() => {
    if (!open || lastStepRef.current === step) return;
    lastStepRef.current = step;

    let live = true;
    void api
      .onboardingInterview({ step, locale, message: "" })
      .then((res) => {
        if (!live) return;
        setHome(res.home_summary);
        setServerDual(res.llm_configured || res.engine === "dual_ready");
        setChoices(res.choices);
        setMessages((prev) => {
          if (prev.length > 0 && prev[prev.length - 1].text === res.reply) return prev;
          return [
            ...prev,
            { id: nextId.current++, role: "lotse", text: res.reply, engine: "rust" },
          ];
        });
      })
      .catch(() => undefined);

    return () => {
      live = false;
    };
  }, [open, step, locale]);

  useEffect(() => () => abortRef.current?.abort(), []);

  useEffect(() => {
    const el = logRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [messages, busy]);

  const sendMessage = async (raw: string) => {
    const text = raw.trim();
    if (!text || busy) return;
    setInput("");
    setBusy(true);

    const userMsg: ChatMessage = { id: nextId.current++, role: "user", text };
    setMessages((prev) => [...prev, userMsg]);

    try {
      const res = await api.onboardingInterview({ step, locale, message: text });
      setHome(res.home_summary);
      const isDualNow = llmReady || res.llm_configured || res.engine === "dual_ready";
      setServerDual(res.llm_configured || res.engine === "dual_ready");
      setChoices(res.choices);

      const effectiveLocale = res.patch.locale || locale;
      const patchTags = describeOnboardingPatch(res.patch, effectiveLocale);
      const handledDeterministically =
        !isPatchEmpty(res.patch) || res.complete || res.next_step !== step;

      if (handledDeterministically) {
        lastStepRef.current = res.next_step;
        onApplyPatch(res.patch, res.next_step, res.complete);
        setMessages((prev) => [
          ...prev,
          {
            id: nextId.current++,
            role: "lotse",
            text: res.reply,
            engine: "rust",
            applied: patchTags.length > 0 ? patchTags : undefined,
          },
        ]);
        return;
      }

      if (isDualNow && aiMode) {
        const aiId = nextId.current++;
        setMessages((prev) => [
          ...prev,
          { id: aiId, role: "lotse", text: "", engine: "ai" },
        ]);

        const history: TrainerTurn[] = messages.slice(-6).map((m) => ({
          role: m.role === "user" ? "user" : "assistant",
          content: m.text,
        }));

        abortRef.current?.abort();
        const ctrl = new AbortController();
        abortRef.current = ctrl;
        let streamed = "";
        let failed = false;

        try {
          await api.trainerChat(
            {
              message: text,
              language: effectiveLocale,
              history,
              context: { tab: "onboarding", subview: stepSlug(step) },
            },
            (ev) => {
              if (ev.type === "delta" && ev.text) {
                streamed += ev.text;
                const snapshot = streamed;
                setMessages((prev) =>
                  prev.map((m) => (m.id === aiId ? { ...m, text: snapshot } : m)),
                );
              } else if (ev.type === "done" && ev.text) {
                streamed = ev.text;
                const snapshot = streamed;
                setMessages((prev) =>
                  prev.map((m) => (m.id === aiId ? { ...m, text: snapshot } : m)),
                );
              } else if (ev.type === "error") {
                failed = true;
              } else if (ev.type === "choices" && ev.choices.length > 0) {
                setChoices(
                  ev.choices.map((label, idx) => ({
                    id: `ai-${idx}`,
                    label,
                    message: label,
                  })),
                );
              }
            },
            ctrl.signal,
          );
        } catch {
          failed = true;
        }

        if (failed || !streamed.trim()) {
          setMessages((prev) =>
            prev.map((m) =>
              m.id === aiId ? { ...m, text: res.reply, engine: "rust" } : m,
            ),
          );
        }
        return;
      }

      setMessages((prev) => [
        ...prev,
        { id: nextId.current++, role: "lotse", text: res.reply, engine: "rust" },
      ]);
    } catch {
      // Offline / unexpected network glitch: leave the synchronized form on the right untouched.
    } finally {
      setBusy(false);
    }
  };

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    void sendMessage(input);
  };

  return (
    <aside className="onboarding-chat" aria-label={copy.assistantName}>
      <div className="onboarding-chat-head">
        <div className="onboarding-chat-title-row">
          <span
            className={`onboarding-engine-dot ${dualActive ? "is-dual" : "is-rust"}`}
            aria-hidden="true"
          />
          <p className="onboarding-engine-badge" role="status">
            {dualActive ? copy.dualBadge : copy.rustBadge}
          </p>
          {dualCapable ? (
            <button
              type="button"
              className="ghost onboarding-engine-toggle"
              aria-label={copy.aiToggleLabel}
              aria-pressed={aiMode}
              onClick={() => setAiMode((prev) => !prev)}
            >
              {aiMode ? copy.aiToggleAuto : copy.aiToggleOffline}
            </button>
          ) : null}
        </div>
        <p className="onboarding-chat-sub">
          {dualActive ? copy.subtitleDual : copy.subtitleOffline}
        </p>
        {home ? (
          <div className="onboarding-home-chips">
            <span className="onboarding-home-chip">
              <strong>{home.areas}</strong> {copy.rooms}
            </span>
            <span className="onboarding-home-chip">
              <strong>{home.entities}</strong> {copy.devices}
            </span>
            <span className="onboarding-home-chip">
              <strong>{home.leftover}</strong> {copy.open}
            </span>
          </div>
        ) : null}
      </div>

      <div ref={logRef} className="onboarding-log" role="log" aria-live="polite">
        {messages.map((msg) => (
          <div
            key={msg.id}
            className={`onboarding-bubble ${msg.role === "user" ? "is-user" : "is-lotse"}`}
          >
            <p className="onboarding-bubble-text">
              {msg.text || (busy ? copy.thinking : "")}
            </p>
            {msg.applied && msg.applied.length > 0 ? (
              <div className="onboarding-applied-row">
                <span className="onboarding-applied-pill">
                  {copy.appliedPrefix}: {msg.applied.join(" · ")}
                </span>
              </div>
            ) : null}
          </div>
        ))}
      </div>

      {choices.length > 0 ? (
        <div className="onboarding-choices">
          {choices.map((item) => (
            <button
              key={item.id}
              type="button"
              className="onboarding-choice-chip"
              disabled={busy}
              onClick={() => void sendMessage(item.message)}
            >
              {item.label}
            </button>
          ))}
        </div>
      ) : null}

      <form className="onboarding-input-row" onSubmit={handleSubmit}>
        <input
          type="text"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder={copy.placeholder}
          aria-label={copy.placeholder}
          disabled={busy}
        />
        <button type="submit" className="primary" disabled={busy || !input.trim()}>
          {copy.send}
        </button>
      </form>
    </aside>
  );
}
