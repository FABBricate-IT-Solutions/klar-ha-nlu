import { Code2Icon, FlaskConicalIcon, PlusIcon, RotateCcwIcon, SparklesIcon, Trash2Icon } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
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

const INTENT_HINTS_DE: Record<string, string> = {
  HassTurnOn: "Einschalten / Aktivieren",
  HassTurnOff: "Ausschalten / Deaktivieren",
  HassToggle: "Umschalten",
  HassLightSet: "Licht (Helligkeit / Farbe)",
  HassGetState: "Zustand / Sensor abfragen",
  HassClimateSetTemperature: "Temperatur einstellen",
  HassSetPosition: "Rollladen / Position setzen",
  HassListAddItem: "Auf Liste setzen",
};

const INTENT_HINTS_EN: Record<string, string> = {
  HassTurnOn: "Turn on / Activate",
  HassTurnOff: "Turn off / Deactivate",
  HassToggle: "Toggle",
  HassLightSet: "Light (brightness / color)",
  HassGetState: "Query state / sensor",
  HassClimateSetTemperature: "Set temperature",
  HassSetPosition: "Set cover position",
  HassListAddItem: "Add item to list",
};

function formatIntentOption(name: string, de: boolean): string {
  const hint = (de ? INTENT_HINTS_DE : INTENT_HINTS_EN)[name];
  return hint ? `${name} — ${hint}` : name;
}

export function CustomPage({
  t,
  locale,
  languages,
  embedded,
}: {
  t: Messages;
  locale: Locale;
  languages?: string[];
  embedded?: boolean;
}) {
  const de = locale.toLowerCase().startsWith("de");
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
    const savedIntent = sessionStorage.getItem(TEACH_INTENT_KEY);
    if (savedIntent && intents.includes(savedIntent)) {
      setIntent(savedIntent);
      sessionStorage.removeItem(TEACH_INTENT_KEY);
    }
  }, [intents]);

  const persist = async (next: CustomRule[], label: string): Promise<boolean> => {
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

  const runPreview = async (overrideText?: string) => {
    const text = (overrideText ?? previewText).trim() || phrase.trim();
    if (!text) return;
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
    <div className={embedded ? "flex flex-col gap-4" : "page flex flex-col gap-4"}>
      {!embedded ? (
        <section className="klar-settings-hero">
          <div className="min-w-0">
            <h1 className="m-0">{t.custom}</h1>
            <p className="muted m-0 text-sm">{t.customHint}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" size="sm" type="button" onClick={() => setJsonMode(!jsonMode)}>
              <Code2Icon className="size-3.5" />
              {t.advancedJson}
            </Button>
            <Button size="sm" type="button" disabled={!overlay} onClick={() => (jsonMode ? void saveJson() : void add())}>
              <PlusIcon className="size-3.5" />
              {jsonMode ? t.save : t.addPhrase}
            </Button>
          </div>
        </section>
      ) : null}

      {jsonMode ? (
        <Card className="klar-surface-card">
          <CardHeader className="pb-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-2 text-base">
                <Code2Icon className="size-4 text-primary shrink-0" aria-hidden="true" />
                {t.advancedJson}
              </CardTitle>
              <div className="flex gap-2">
                <Button variant="outline" size="sm" type="button" onClick={() => setJsonMode(false)}>
                  {de ? "Visueller Editor" : "Visual editor"}
                </Button>
                <Button size="sm" type="button" disabled={!overlay} onClick={() => void saveJson()}>
                  {t.save}
                </Button>
              </div>
            </div>
          </CardHeader>
          <CardContent>
            <textarea
              value={jsonBody}
              onChange={(ev) => {
                setJsonBody(ev.target.value);
                setJsonDirty(true);
              }}
              className="mono text-xs"
              style={{ minHeight: 320 }}
            />
          </CardContent>
        </Card>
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

          <section className="grid grid-cols-1 gap-4 lg:grid-cols-12 items-start">
            {/* Step 2: Action, Target & Save */}
            <Card className="lg:col-span-6 klar-surface-card">
              <CardHeader className="pb-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <CardTitle className="flex items-center gap-2 text-base">
                    <span className="klar-step-badge">2</span>
                    <span>{t.guideSentencesIntent}</span>
                  </CardTitle>
                  <Button variant="ghost" size="sm" type="button" onClick={() => setJsonMode(true)}>
                    <Code2Icon className="size-3.5" />
                    {t.advancedJson}
                  </Button>
                </div>
                <CardDescription>
                  {de
                    ? "Verknüpfe dein Muster oben mit einem Home-Assistant-Intent und optional einem Zielgerät."
                    : "Connect your pattern above to a Home Assistant intent and optional target entity."}
                </CardDescription>
              </CardHeader>
              <CardContent className="flex flex-col gap-3.5">
                <div className="flex flex-col gap-1.5">
                  <label htmlFor="klar-custom-phrase" className="m-0 text-xs font-medium text-muted-foreground">
                    {t.guideSentencesPhrase}
                  </label>
                  <Input
                    id="klar-custom-phrase"
                    className="mono text-xs"
                    value={phrase}
                    onChange={(ev) => setPhrase(ev.target.value)}
                    placeholder={de ? "{turn_on} {area} oder exakter Satz…" : "{turn_on} {area} or exact sentence…"}
                  />
                </div>
                <div className="flex flex-col gap-1.5">
                  <label htmlFor="klar-custom-intent" className="m-0 text-xs font-medium text-muted-foreground">
                    {t.guideSentencesIntent}
                  </label>
                  <select id="klar-custom-intent" value={intent} onChange={(ev) => setIntent(ev.target.value)}>
                    {intents.map((name) => (
                      <option key={name} value={name}>
                        {formatIntentOption(name, de)}
                      </option>
                    ))}
                  </select>
                </div>
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div className="flex flex-col gap-1.5">
                    <label className="m-0 text-xs font-medium text-muted-foreground">{t.entityId}</label>
                    <SearchSelect
                      value={entityId}
                      options={withCurrent(entityOptions, entityId)}
                      onChange={setEntityId}
                      placeholder="light.living_room"
                    />
                  </div>
                  <div className="flex flex-col gap-1.5">
                    <label htmlFor="klar-custom-summary" className="m-0 text-xs font-medium text-muted-foreground">
                      {t.slots}
                    </label>
                    <Input
                      id="klar-custom-summary"
                      value={summary}
                      onChange={(ev) => setSummary(ev.target.value)}
                      placeholder="summary"
                    />
                  </div>
                </div>
                <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                  <Button type="button" disabled={!overlay || !phrase.trim()} onClick={() => void add()}>
                    <PlusIcon className="size-4" />
                    {t.addPhrase}
                  </Button>
                  {status ? <span className="caption m-0">{status}</span> : null}
                </div>
              </CardContent>
            </Card>

            {/* Step 3: Live 67-Language Simulator */}
            <Card className="lg:col-span-6 klar-surface-card">
              <CardHeader className="pb-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <CardTitle className="flex items-center gap-2 text-base">
                    <span className="klar-step-badge">3</span>
                    <span>{t.guideSentencesTest}</span>
                  </CardTitle>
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
                <CardDescription>
                  {de
                    ? "Teste deinen Entwurf sofort — bevor du ihn speicherst."
                    : "Test your draft live before saving it."}
                </CardDescription>
              </CardHeader>
              <CardContent className="flex flex-col gap-3">
                <div className="flex flex-wrap gap-2">
                  <Input
                    className="flex-1 min-w-[180px]"
                    value={previewText}
                    onChange={(ev) => setPreviewText(ev.target.value)}
                    onKeyDown={(ev) => {
                      if (ev.key === "Enter") {
                        ev.preventDefault();
                        void runPreview();
                      }
                    }}
                    placeholder={sCopy.simPlaceholder}
                  />
                  <Button variant="secondary" type="button" onClick={() => void runPreview()}>
                    <FlaskConicalIcon className="size-3.5" />
                    {t.explainRule}
                  </Button>
                  {history.length > 0 ? (
                    <Button variant="ghost" size="icon-sm" type="button" title={t.rollback} onClick={() => void rollback()}>
                      <RotateCcwIcon className="size-3.5" />
                    </Button>
                  ) : null}
                </div>

                {explain ? (
                  <div className="klar-hero-result" data-band={explain.decision} role="status">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <DecisionBadge decision={explain.decision} />
                      <span className="chip">{explain.language.toUpperCase()}</span>
                      {explain.policy_trace?.match?.id ? <span className="chip intent">{explain.policy_trace.match.id}</span> : null}
                      <span className="mono text-[11px]">{Math.round(explain.confidence * 100)}%</span>
                    </div>
                    <p className="text-sm font-medium m-0 mt-1">
                      {explain.speech}
                      {explain.reply ? ` · ${explain.reply}` : ""}
                    </p>
                    {explain.evidence?.length ? (
                      <div className="flex flex-wrap gap-1 mt-1">
                        {explain.evidence.slice(0, 4).map((ev) => (
                          <span key={ev} className="chip text-[11px]">{ev}</span>
                        ))}
                      </div>
                    ) : null}
                  </div>
                ) : (
                  <div className="rounded-xl border border-dashed border-border/70 bg-muted/10 px-4 py-5 text-center text-xs text-muted-foreground">
                    {de
                      ? "Tippe einen Beispielsatz ein und drücke Enter, um das Live-Matching zu sehen."
                      : "Type a sample sentence and press Enter to see live matching."}
                  </div>
                )}
              </CardContent>
            </Card>
          </section>
        </>
      )}

      {/* Saved Custom Sentences & Patterns */}
      <Card className="klar-surface-card">
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <SparklesIcon className="size-4 text-primary" aria-hidden="true" />
              {de ? "Gespeicherte Sätze & Muster" : "Saved sentences & patterns"}
            </CardTitle>
            <span className="chip mono text-xs">{rules.length}</span>
          </div>
        </CardHeader>
        <CardContent className="flex flex-col gap-2.5">
          {offline ? <p className="muted m-0 text-sm">{t.engineOffline}</p> : null}
          {!offline && rules.length === 0 ? (
            <div className="rounded-xl border border-dashed border-border/70 bg-muted/10 py-8 px-4 text-center text-sm text-muted-foreground">
              {sentencesEmpty(t)}
            </div>
          ) : null}
          {rules.map((rule, index) => {
            const isPattern = rule.phrase.includes("{");
            return (
              <div className="klar-routine-flow" key={`${rule.phrase}-${index}`}>
                <div className="flex flex-col gap-1.5 min-w-0 flex-1">
                  {isPattern ? (
                    <PatternBlockChain phrase={rule.phrase} locale={locale} />
                  ) : (
                    <strong className="text-sm">{rule.phrase}</strong>
                  )}
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="chip text-[11px]">{isPattern ? sCopy.patternBadge : sCopy.literalBadge}</span>
                    <span className="chip intent text-[11px]">{rule.intent}</span>
                    {rule.slots.entity_id ? <span className="chip slot-chip text-[11px]">{rule.slots.entity_id}</span> : null}
                    {rule.slots.summary ? <span className="chip slot-chip text-[11px]">{rule.slots.summary}</span> : null}
                    {isPattern ? <span className="mono text-[11px] text-muted-foreground">{rule.phrase}</span> : null}
                  </div>
                </div>
                <div className="flex items-center gap-1 shrink-0">
                  <Button
                    variant="ghost"
                    size="sm"
                    type="button"
                    onClick={() => {
                      setPreviewText(rule.phrase.replace(/\{[^}]+\}/g, "").trim() || rule.phrase);
                      void runPreview(rule.phrase.replace(/\{[^}]+\}/g, "").trim() || rule.phrase);
                    }}
                  >
                    <FlaskConicalIcon className="size-3.5" />
                  </Button>
                  <Button variant="ghost" size="icon-sm" type="button" aria-label={t.dismiss} onClick={() => void remove(index)}>
                    <Trash2Icon className="size-3.5 text-muted-foreground" />
                  </Button>
                </div>
              </div>
            );
          })}
        </CardContent>
      </Card>
    </div>
  );
}
