import { lazy, Suspense, useEffect, useState } from "react";
import { api, type CustomRule, type LangExplain } from "../api";
import { DecisionBadge } from "../components/DecisionBadge";
import { SearchSelect, useHouseCatalog, withCurrent } from "../components/SearchSelect";
import { sentencesEmpty } from "../components/SetupHint";
import { PatternBlockChain } from "../components/signal-rail/PatternBlocks";
import { signalRailCopy } from "../components/signal-rail/signalRailCopy";
import { TEACH_HEARD_KEY, TEACH_INTENT_KEY } from "../components/TeachFromMiss";
import { assistParseLanguage, type Messages } from "../i18n";
import { saveFailMessage, toastSaved, toastSaveFailed } from "../saveToast";
import type { Locale } from "../types";
import { useLangOverlay } from "../useLangOverlay";

const PatternBuilder = lazy(async () => {
  const mod = await import("../components/signal-rail/PatternBuilder");
  return { default: mod.PatternBuilder };
});

const fallbackIntents = ["HassTurnOn", "HassTurnOff", "HassToggle", "HassLightSet", "HassGetState", "HassClimateSetTemperature"];

export function CustomPage({
  t,
  locale,
  languages,
  embedded,
}: {
  t: Messages;
  locale: Locale;
  /** Assist languages from settings; Explain must use these, not the chrome locale (U-14). */
  languages?: string[];
  embedded?: boolean;
}) {
  const [intents, setIntents] = useState<string[]>(fallbackIntents);
  const { overlay, offline, status, setStatus, replace, hold } = useLangOverlay();
  const rules = overlay?.custom ?? [];
  const language = overlay?.language ?? {};
  const history = overlay?.history ?? [];
  const [phrase, setPhrase] = useState("");
  const [intent, setIntent] = useState(intents[0]);
  const [entityId, setEntityId] = useState("");
  const [summary, setSummary] = useState("");
  const [previewText, setPreviewText] = useState("");
  const [simLang, setSimLang] = useState("");
  const [explain, setExplain] = useState<LangExplain | null>(null);
  const [jsonMode, setJsonMode] = useState(false);
  const [jsonBody, setJsonBody] = useState("[]");
  const [jsonDirty, setJsonDirty] = useState(false);
  const { entityOptions } = useHouseCatalog();
  const sCopy = signalRailCopy(locale);

  useEffect(() => {
    hold(jsonMode && jsonDirty);
    return () => hold(false);
  }, [hold, jsonMode, jsonDirty]);

  useEffect(() => {
    if (jsonDirty) return;
    setJsonBody(JSON.stringify(rules, null, 2));
  }, [rules, jsonDirty]);

  useEffect(() => {
    api.intents().then((names) => { if (names.length) setIntents(names); }).catch(() => undefined);
    const heard = sessionStorage.getItem(TEACH_HEARD_KEY);
    if (heard) {
      setPhrase(heard);
      sessionStorage.removeItem(TEACH_HEARD_KEY);
    }
  }, []);

  useEffect(() => {
    const intent = sessionStorage.getItem(TEACH_INTENT_KEY);
    if (intent && intents.includes(intent)) {
      setIntent(intent);
      sessionStorage.removeItem(TEACH_INTENT_KEY);
    }
  }, [intents]);

  const persist = async (next: CustomRule[], label: string): Promise<boolean> => {
    // `rules` and `language` are empty placeholders until the overlay is loaded.
    if (!overlay) return false;
    try {
      replace(await api.saveLangOverlay({ custom: next, language, label }));
      toastSaved(t);
      setStatus(t.saveOk);
      return true;
    } catch (err) {
      toastSaveFailed(t, err);
      setStatus(saveFailMessage(t, err));
      return false;
    }
  };

  const add = async () => {
    const slots: Record<string, string> = {};
    if (entityId.trim()) slots.entity_id = entityId.trim();
    if (summary.trim()) slots.summary = summary.trim();
    const spoken = phrase.trim();
    const next = [...rules, { phrase: spoken, intent, slots }];
    // Clear the form only after the engine accepts the save.
    if (await persist(next, spoken || "add")) {
      setPhrase("");
      setEntityId("");
      setSummary("");
    }
  };

  const remove = async (index: number) => {
    await persist(rules.filter((_, row) => row !== index), "remove");
  };

  const saveJson = async () => {
    let parsed: CustomRule[];
    try {
      parsed = JSON.parse(jsonBody || "[]") as CustomRule[];
    } catch {
      setStatus(t.invalidJson);
      toastSaveFailed(t, new Error(t.invalidJson));
      return;
    }
    if (!Array.isArray(parsed)) {
      setStatus(t.invalidJson);
      toastSaveFailed(t, new Error(t.invalidJson));
      return;
    }
    await persist(parsed, "json");
    setJsonDirty(false);
  };

  const runPreview = async () => {
    const text = previewText.trim() || phrase.trim();
    if (!text) return;
    // Explain follows the chosen simulator language or Assist language, not the chrome locale (U-14).
    const assistLanguage = simLang || assistParseLanguage(languages ?? [], locale) || locale;
    const draftSlots: Record<string, string> = {};
    if (entityId.trim()) draftSlots.entity_id = entityId.trim();
    if (summary.trim()) draftSlots.summary = summary.trim();
    const draftCustom = phrase.trim().length >= 4 && !rules.some((row) => row.phrase === phrase.trim())
      ? [...rules, { phrase: phrase.trim(), intent, slots: draftSlots }]
      : rules;
    try {
      const out = await api.explainLang({ text, language: assistLanguage, custom: draftCustom });
      setExplain(out);
    } catch (err) {
      setStatus(saveFailMessage(t, err));
    }
  };

  const rollback = async (hash?: string) => {
    replace(await api.rollbackLang(hash));
    setStatus(t.rollback);
  };

  return (
    <div className={embedded ? "" : "page"}>
      {!embedded && (
      <section className="hero">
        <div>
          <h1>{t.custom}</h1>
          <p className="muted">{t.customHint}</p>
        </div>
        <div className="row">
          <button className="ghost" onClick={() => setJsonMode(!jsonMode)}>{t.advancedJson}</button>
          <button className="primary" disabled={!overlay} onClick={() => jsonMode ? saveJson() : add()}>{jsonMode ? t.save : t.addPhrase}</button>
        </div>
      </section>
      )}
      {embedded && (
        <div className="row" style={{ marginBottom: 16 }}>
          <button className="ghost" onClick={() => setJsonMode(!jsonMode)}>{t.advancedJson}</button>
          <button className="primary" disabled={!overlay} onClick={() => jsonMode ? saveJson() : add()}>{jsonMode ? t.save : t.addPhrase}</button>
        </div>
      )}
      {jsonMode ? (
        <textarea
          value={jsonBody}
          onChange={(ev) => {
            setJsonBody(ev.target.value);
            setJsonDirty(true);
          }}
          style={{ minHeight: 320 }}
        />
      ) : (
        <>
          <Suspense fallback={null}>
            <PatternBuilder
              locale={locale}
              phrase={phrase}
              onPhraseChange={setPhrase}
              onPickPreset={(nextPhrase, nextIntent) => {
                setPhrase(nextPhrase);
                if (intents.includes(nextIntent)) setIntent(nextIntent);
              }}
            />
          </Suspense>
          <section className="grid two">
            <div className="card klar-surface-card">
              <label>{t.guideSentencesPhrase}</label>
              <input value={phrase} onChange={(ev) => setPhrase(ev.target.value)} />
              <label>{t.guideSentencesIntent}</label>
              <select value={intent} onChange={(ev) => setIntent(ev.target.value)}>
                {intents.map((name) => <option key={name} value={name}>{name}</option>)}
              </select>
              <label>{t.entityId}</label>
              <SearchSelect
                value={entityId}
                options={withCurrent(entityOptions, entityId)}
                onChange={setEntityId}
                placeholder="light.living_room"
              />
              <label>{t.slots}</label>
              <input value={summary} onChange={(ev) => setSummary(ev.target.value)} placeholder="summary" />
            </div>
            <div className="card klar-surface-card">
              <div className="flex flex-wrap items-center justify-between gap-2 mb-1">
                <label className="m-0">{t.guideSentencesTest}</label>
                <div className="klar-segmented" role="group" aria-label={sCopy.simTitle}>
                  {(["", "de", "en", "fr", "es"] as const).map((code) => (
                    <button
                      key={code || "auto"}
                      type="button"
                      className={simLang === code ? "is-active" : ""}
                      onClick={() => setSimLang(code)}
                    >
                      {code ? code.toUpperCase() : "AUTO"}
                    </button>
                  ))}
                </div>
              </div>
              <input value={previewText} onChange={(ev) => setPreviewText(ev.target.value)} placeholder={sCopy.simPlaceholder} />
              <div className="row" style={{ marginTop: 12 }}>
                <button className="secondary" type="button" onClick={runPreview}>{t.explainRule}</button>
                <button className="ghost" type="button" onClick={() => rollback()}>{t.rollback}</button>
              </div>
              {explain ? (
                <div className="klar-hero-result mt-3" data-band={explain.decision} role="status">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <DecisionBadge decision={explain.decision} />
                    <span className="chip">{explain.language.toUpperCase()}</span>
                    {explain.policy_trace?.match?.id ? <span className="chip intent">{explain.policy_trace.match.id}</span> : null}
                    <span className="mono text-[11px]">{Math.round(explain.confidence * 100)}%</span>
                  </div>
                  <p className="text-sm font-medium m-0 mt-1.5">
                    {explain.speech}
                    {explain.reply ? ` · ${explain.reply}` : ""}
                  </p>
                  {explain.evidence?.length ? (
                    <div className="flex flex-wrap gap-1 mt-1.5">
                      {explain.evidence.slice(0, 4).map((ev) => (
                        <span key={ev} className="chip text-[11px]">{ev}</span>
                      ))}
                    </div>
                  ) : null}
                </div>
              ) : null}
            </div>
          </section>
        </>
      )}
      <section className="card klar-surface-card" style={{ marginTop: 16 }}>
        {offline && <p className="muted">{t.engineOffline}</p>}
        {!offline && rules.length === 0 && (
          <p className="muted">{sentencesEmpty(t)}</p>
        )}
        {rules.map((rule, index) => {
          const isPattern = rule.phrase.includes("{");
          return (
            <div className="list-row klar-rule-row" key={`${rule.phrase}-${index}`} style={{ marginTop: 8 }}>
              <div className="flex flex-col gap-1.5 min-w-0 flex-1">
                {isPattern ? (
                  <PatternBlockChain phrase={rule.phrase} locale={locale} />
                ) : (
                  <strong>{rule.phrase}</strong>
                )}
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="chip">{isPattern ? sCopy.patternBadge : sCopy.literalBadge}</span>
                  <span className="chip intent">{rule.intent}</span>
                  {rule.slots.entity_id && <span className="chip slot-chip">{rule.slots.entity_id}</span>}
                  {rule.slots.summary && <span className="chip slot-chip">{rule.slots.summary}</span>}
                  {isPattern ? <span className="mono text-[11px] text-muted-foreground">{rule.phrase}</span> : null}
                </div>
              </div>
              <button className="ghost danger" type="button" onClick={() => remove(index)}>{t.deleteSelected}</button>
            </div>
          );
        })}
      </section>
      {history.length > 0 && (
        <section className="card" style={{ marginTop: 16 }}>
          <h2>{t.rollback}</h2>
          {history.slice(0, 6).map((row) => (
            <div className="row" key={row.hash} style={{ marginTop: 8 }}>
              <span className="muted">{row.label}</span>
              <button className="ghost" onClick={() => rollback(row.hash)}>{row.hash.slice(0, 8)}</button>
            </div>
          ))}
        </section>
      )}
      {status && <p className="muted">{status}</p>}
    </div>
  );
}
