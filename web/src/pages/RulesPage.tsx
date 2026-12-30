import { MessageSquareIcon, PlayIcon, ShieldIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { useScrollableTabRail } from "@/components/ui/useScrollableTabRail";
import { api, type LangOverlay } from "../api";
import { Guide } from "../components/Guide";
import { HouseLane } from "../components/HouseLane";
import { LexiconLane } from "../components/LexiconLane";
import { type PolicyLane } from "../components/PolicyPath";
import { useHouseCatalog } from "../components/SearchSelect";
import { signalRailCopy } from "../components/signal-rail/signalRailCopy";
import { type Messages } from "../i18n";
import { saveFailMessage, toastSaved, toastSaveFailed } from "../saveToast";
import { bakeVariants, pruneSpeechBank } from "../speechBank";
import type { EvaluateOut, Locale, MatchCatalogRow, MatchControl, PolicyRule, RulesView, SpeechBank } from "../types";
import { CustomPage } from "./CustomPage";
import { RoutinesPage } from "./RoutinesPage";

const ChangeHistoryCard = lazy(async () => {
  const mod = await import("../components/ChangeHistoryCard");
  return { default: mod.ChangeHistoryCard };
});

const SignalRailStudio = lazy(async () => {
  const mod = await import("../components/signal-rail/SignalRailStudio");
  return { default: mod.SignalRailStudio };
});

// App must scope any chrome hero (Speichern / Regel) to rules_view === "policies".

const fallbackIntents = ["HassTurnOn", "HassTurnOff", "HassToggle", "HassLightSet", "HassGetState", "HassClimateSetTemperature"];

const PANEL_LANES: Exclude<PolicyLane, "match">[] = ["language", "house"];

function newRule(): PolicyRule {
  // Disabled until the operator fills a when clause (U-09).
  return { id: `rule-${Date.now().toString(36)}`, enabled: false, label: "", when: {}, effect: "confirm" };
}

function whenIsEmpty(when: PolicyRule["when"]): boolean {
  return !when.intent && !when.domain && !when.area && !when.entity_id && !when.floor && !when.name && !when.phrase && !when.area_wide;
}

function rulesHint(t: Messages, view: RulesView): string {
  switch (view) {
    case "routines": return t.rulesRoutinesHint;
    case "sentences": return t.rulesSentencesHint;
    case "policies": return t.rulesPoliciesHint;
    default: { const _never: never = view; return _never; }
  }
}

function laneTitle(t: Messages, lane: PolicyLane): string {
  switch (lane) {
    case "match": return t.laneMatch;
    case "language": return t.laneLanguage;
    case "house": return t.laneHouse;
    default: { const _never: never = lane; return _never; }
  }
}

export function RulesPage({
  t,
  locale,
  personality,
  languages,
  rulesView,
  onRulesView,
}: {
  t: Messages;
  locale: Locale;
  personality: string;
  languages: string[];
  rulesView?: RulesView;
  onRulesView?: (view: RulesView) => void;
}) {
  const [localView, setLocalView] = useState<RulesView>(rulesView ?? "routines");
  const view = rulesView ?? localView;
  const setView = (next: RulesView) => {
    if (rulesView === undefined) setLocalView(next);
    onRulesView?.(next);
  };
  const [rules, setRules] = useState<PolicyRule[]>([]);
  const [bank, setBank] = useState<SpeechBank>({ entries: [] });
  const [selected, setSelected] = useState(0);
  const [utterance, setUtterance] = useState("");
  const [evalOut, setEvalOut] = useState<EvaluateOut | null>(null);
  const [evalBusy, setEvalBusy] = useState(false);
  const [previewHits, setPreviewHits] = useState<{ matched: number; scanned: number; with_text: number } | null>(null);
  const [previewBusy, setPreviewBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [intents, setIntents] = useState<string[]>(fallbackIntents);
  const [catalog, setCatalog] = useState<MatchCatalogRow[]>([]);
  const [seeds, setSeeds] = useState<PolicyRule[]>([]);
  const [matchControls, setMatchControls] = useState<MatchControl[]>([]);
  const [overlay, setOverlay] = useState<LangOverlay | null>(null);
  // False until the engine's rules were read; `rules` is an empty placeholder until then.
  const [rulesLoaded, setRulesLoaded] = useState(false);
  /** Snapshot of the last loaded/saved bundle; a differing GET means an external write. */
  const [baseline, setBaseline] = useState("");
  const [lane, setLane] = useState<PolicyLane>("match");
  const [selectedMatch, setSelectedMatch] = useState(0);
  const [selectedSeed, setSelectedSeed] = useState<string | undefined>();
  const { entityOptions, rooms, domains, floors } = useHouseCatalog();
  const current = rules[selected];
  const seedIds = useMemo(() => new Set(seeds.map((seed) => seed.id)), [seeds]);
  const intentOptions = useMemo(
    () => intents.map((name) => ({ value: name, label: name })),
    [intents],
  );
  const railCopy = signalRailCopy(locale);
  const subnavRef = useRef<HTMLElement | null>(null);
  useScrollableTabRail(subnavRef, view);
  const currentSnapshot = useMemo(
    () => JSON.stringify({ policies: rules, speech_bank: bank, match_controls: matchControls }),
    [rules, bank, matchControls],
  );
  const isDirty = rulesLoaded && Boolean(baseline) && currentSnapshot !== baseline;

  const discardChanges = () => {
    if (!baseline) return;
    try {
      const parsed = JSON.parse(baseline) as {
        policies: PolicyRule[];
        speech_bank: SpeechBank;
        match_controls: MatchControl[];
      };
      setRules(parsed.policies);
      setBank(parsed.speech_bank);
      setMatchControls(parsed.match_controls || []);
      setStatus("");
    } catch {
      /* ignore */
    }
  };

  const loadPolicies = () =>
    api.policies().then((bundle) => {
      setRules(bundle.policies);
      setBank(bundle.speech_bank);
      setMatchControls(bundle.match_controls || []);
      setRulesLoaded(true);
      setBaseline(JSON.stringify({
        policies: bundle.policies,
        speech_bank: bundle.speech_bank,
        match_controls: bundle.match_controls || [],
      }));
    }).catch((err) => setStatus(String(err)));

  useEffect(() => {
    void loadPolicies();
    api.policiesCatalog().then((body) => {
      setCatalog(body.matches);
      setSeeds(body.seeds || []);
    }).catch((err) => setStatus(String(err)));
    api.langOverlay().then(setOverlay).catch((err) => setStatus(String(err)));
    api.intents().then((names) => { if (names.length) setIntents(names); }).catch(() => undefined);
  }, []);

  // Trainer (Lotse) writes rules on the engine; refetch so the next Save does not wipe them.
  useEffect(() => {
    const onLotse = (event: Event) => {
      const tool = (event as CustomEvent<{ tool?: string }>).detail?.tool;
      if (
        tool &&
        tool !== "apply_house" &&
        tool !== "apply_match" &&
        tool !== "apply_lexicon" &&
        tool !== "apply_phrases" &&
        tool !== "apply_speech"
      ) {
        return;
      }
      void loadPolicies().then(() => setStatus(t.rulesReloaded));
      api.langOverlay().then(setOverlay).catch(() => undefined);
    };
    window.addEventListener("klar-lotse-applied", onLotse);
    return () => window.removeEventListener("klar-lotse-applied", onLotse);
  }, [t.rulesReloaded]);

  const persist = async (next: PolicyRule[], nextBank = bank, nextControls = matchControls) => {
    if (!rulesLoaded) return;
    try {
      // Conflict check: if the engine moved since we loaded, take its copy and ask the operator to review.
      const current = await api.policies();
      const server = JSON.stringify({
        policies: current.policies,
        speech_bank: current.speech_bank,
        match_controls: current.match_controls || [],
      });
      if (baseline && server !== baseline) {
        setRules(current.policies);
        setBank(current.speech_bank);
        setMatchControls(current.match_controls || []);
        setBaseline(server);
        toastSaveFailed(t, new Error(t.saveConflict));
        setStatus(t.saveConflict);
        return;
      }
      const saved = await api.savePolicies({ policies: next, speech_bank: nextBank, match_controls: nextControls });
      setRules(saved.policies);
      setBank(saved.speech_bank);
      setMatchControls(saved.match_controls || []);
      setBaseline(JSON.stringify({
        policies: saved.policies,
        speech_bank: saved.speech_bank,
        match_controls: saved.match_controls || [],
      }));
      toastSaved(t);
      setStatus(t.saveOk);
    } catch (err) {
      toastSaveFailed(t, err);
      setStatus(saveFailMessage(t, err));
    }
  };

  const update = (patch: Partial<PolicyRule>) => {
    if (!current) return;
    const next = rules.map((rule, index) => (index === selected ? { ...rule, ...patch } : rule));
    setRules(next);
  };

  const updateWhen = (key: keyof PolicyRule["when"], value: string) => {
    if (!current) return;
    update({ when: { ...current.when, [key]: value || undefined } });
  };

  const updateWhenEntity = (entityId: string) => {
    if (!current) return;
    const next = { ...current.when, entity_id: entityId || undefined };
    if (entityId && !current.when.domain) {
      const domain = entityId.split(".")[0];
      if (domain) next.domain = domain;
    }
    update({ when: next });
  };

  const move = (from: number, to: number) => {
    if (to < 0 || to >= rules.length) return;
    const next = [...rules];
    const [row] = next.splice(from, 1);
    next.splice(to, 0, row);
    setRules(next);
    setSelected(to);
  };

  const evaluate = async (overrideText?: string) => {
    const text = (overrideText ?? utterance).trim();
    if (!text) return;
    setEvalBusy(true);
    try {
      setEvalOut(await api.evaluatePolicies({
        text,
        language: languages.length === 1 ? languages[0] : undefined,
        policies: rules,
        match_controls: matchControls,
      }));
    } finally {
      setEvalBusy(false);
    }
  };

  const previewAgainstJournal = async () => {
    if (!current) return;
    setPreviewBusy(true);
    try {
      const out = await api.previewPolicyTurns({
        rule_id: current.id,
        language: languages.length === 1 ? languages[0] : undefined,
        policies: rules,
        match_controls: matchControls,
        last: 50,
      });
      setPreviewHits({ matched: out.matched, scanned: out.scanned, with_text: out.with_text });
    } catch (err) {
      setStatus(String(err));
      setPreviewHits(null);
    } finally {
      setPreviewBusy(false);
    }
  };

  const scrollToTarget = (id: string) => {
    const el = document.getElementById(id);
    if (el && typeof el.scrollIntoView === "function") {
      el.scrollIntoView({ behavior: "smooth", block: "nearest" });
    }
  };

  const selectLane = (next: PolicyLane, id?: string) => {
    setLane(next);
    switch (next) {
      case "match":
        if (id) {
          const index = catalog.findIndex((row) => row.id === id);
          if (index >= 0) setSelectedMatch(index);
        }
        scrollToTarget("klar-matcher-rail");
        break;
      case "language":
        if (id) setSelectedSeed(id);
        scrollToTarget("klar-lane-language");
        break;
      case "house":
        if (id && seedIds.has(id)) {
          setLane("language");
          setSelectedSeed(id);
          scrollToTarget("klar-lane-language");
          break;
        }
        if (id) {
          const index = rules.findIndex((rule) => rule.id === id);
          if (index >= 0) setSelected(index);
        }
        scrollToTarget("klar-lane-house");
        break;
      default: {
        const _never: never = next;
        return _never;
      }
    }
  };

  const addRule = () => {
    const next = [...rules, newRule()];
    setRules(next);
    setSelected(next.length - 1);
    setLane("house");
    scrollToTarget("klar-lane-house");
  };

  const removeRule = async (id: string) => {
    const next = rules.filter((item) => item.id !== id);
    const nextBank = { entries: pruneSpeechBank(bank.entries, next.map((rule) => rule.id)) };
    setBank(nextBank);
    setSelected((index) => Math.min(index, Math.max(0, next.length - 1)));
    await persist(next, nextBank);
  };

  const bake = () => {
    if (!current) return;
    const entry = bakeVariants(current.id, current.effect, personality, languages.length ? languages : [locale]);
    const capped = pruneSpeechBank(
      [...bank.entries.filter((item) => item.rule_id !== current.id), entry],
      rules.map((rule) => rule.id),
    );
    setBank({ entries: capped });
  };

  return (
    <div className={`page${view === "policies" ? " policy-workbench" : ""}`}>
      <section className="klar-settings-hero mb-5">
        <div className="flex flex-col gap-1.5 min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <ShieldIcon className="size-4" />
            </span>
            <h1 className="m-0">{t.rules}</h1>
          </div>
          <p className="muted m-0 text-sm">{rulesHint(t, view)}</p>
        </div>
        {view === "policies" && (
          <div className="row">
            <button
              className={isDirty ? "primary" : "secondary"}
              type="button"
              disabled={!rulesLoaded}
              onClick={() => persist(rules)}
            >
              {t.save}
            </button>
            <button className={isDirty ? "secondary" : "primary"} type="button" disabled={!rulesLoaded} onClick={addRule}>
              {t.addRule}
            </button>
          </div>
        )}
      </section>
      <nav ref={subnavRef} className="subnav">
        <button className={view === "routines" ? "active" : ""} type="button" onClick={() => setView("routines")}>
          <PlayIcon className="size-3.5" aria-hidden="true" />
          {t.routines}
        </button>
        <button className={view === "sentences" ? "active" : ""} type="button" onClick={() => setView("sentences")}>
          <MessageSquareIcon className="size-3.5" aria-hidden="true" />
          {t.sentences}
        </button>
        <button className={view === "policies" ? "active" : ""} type="button" onClick={() => setView("policies")}>
          <ShieldIcon className="size-3.5" aria-hidden="true" />
          {t.policies}
        </button>
      </nav>
      {view === "routines" && (
        <>
          <Guide
            title={t.rulesRoutinesHint}
            steps={[
              { id: "say", label: t.guideRoutinesSay, hint: t.guideRoutinesSayHint },
              { id: "script", label: t.guideRoutinesScript, hint: t.guideRoutinesScriptHint },
            ]}
          />
          <RoutinesPage t={t} />
        </>
      )}
      {view === "sentences" && (
        <>
          <Guide
            title={t.rulesSentencesHint}
            steps={[
              { id: "phrase", label: t.guideSentencesPhrase, hint: t.guideSentencesPhraseHint },
              { id: "intent", label: t.guideSentencesIntent, hint: t.guideSentencesIntentHint },
              { id: "test", label: t.guideSentencesTest, hint: t.guideSentencesTestHint },
            ]}
          />
          <CustomPage t={t} locale={locale} languages={languages} embedded />
        </>
      )}
      {view === "policies" && (
        <>
          {isDirty ? (
            <div className="klar-dirty-bar" role="status">
              <div className="min-w-0">
                <strong className="text-xs block">{t.unsavedChanges}</strong>
                <span className="muted text-xs">{railCopy.unsavedHint}</span>
              </div>
              <div className="row shrink-0">
                <button className="ghost" type="button" onClick={discardChanges}>
                  {t.discardChanges}
                </button>
                <button className="primary" type="button" onClick={() => persist(rules)}>
                  {railCopy.saveNow}
                </button>
              </div>
            </div>
          ) : null}
          <Suspense fallback={null}>
            <SignalRailStudio
              t={t}
              locale={locale}
              catalog={catalog}
              controls={matchControls}
              selectedMatch={selectedMatch}
              customCount={overlay?.custom?.length ?? 0}
              houseCount={rules.filter((rule) => !seedIds.has(rule.id)).length}
              evalText={utterance}
              evalOut={evalOut}
              evalBusy={evalBusy}
              canPreview={Boolean(current)}
              previewBusy={previewBusy}
              previewHits={previewHits}
              onEvalTextChange={setUtterance}
              onRunEval={(text) => { void evaluate(text); }}
              onPreview={() => { void previewAgainstJournal(); }}
              onSelectMatch={setSelectedMatch}
              onChangeControls={setMatchControls}
              onSelectLane={selectLane}
              onOpenPatterns={() => setView("sentences")}
            />
          </Suspense>
          <nav className="policy-lane-tabs klar-policy-lane-tabs" aria-label={t.laneTabs}>
            {PANEL_LANES.map((item) => (
              <button
                key={item}
                type="button"
                className={(lane === "match" ? item === "language" : lane === item) ? "active" : ""}
                onClick={() => setLane(item)}
              >
                {laneTitle(t, item)}
              </button>
            ))}
          </nav>
          <section className="klar-policy-grid">
            <article
              id="klar-lane-language"
              className={`klar-policy-panel${lane === "language" ? " is-active" : ""}${lane === "language" || lane === "match" ? " is-mobile-open" : ""}`}
              data-lane="language"
            >
              <LexiconLane
                t={t}
                locale={locale}
                overlay={overlay}
                seeds={seeds}
                house={rules}
                selectedSeed={selectedSeed}
                onSelectSeed={(id) => {
                  setLane("language");
                  setSelectedSeed(id);
                }}
                onSaved={setOverlay}
                onHouse={(next) => { void persist(next); }}
                onStatus={setStatus}
                houseLoaded={rulesLoaded}
              />
            </article>
            <article
              id="klar-lane-house"
              className={`klar-policy-panel${lane === "house" ? " is-active" : ""}${lane === "house" ? " is-mobile-open" : ""}`}
              data-lane="house"
            >
              {current && whenIsEmpty(current.when) ? (
                <p className="danger px-4 pt-3 m-0" role="status">{t.emptyWhenRule}</p>
              ) : null}
              <HouseLane
                t={t}
                locale={locale}
                rules={rules}
                seedIds={seedIds}
                selected={selected}
                bank={bank}
                intentOptions={intentOptions}
                entityOptions={entityOptions}
                rooms={rooms}
                domains={domains}
                floors={floors}
                rulesLoaded={rulesLoaded}
                onAddRule={addRule}
                onSelect={(index) => {
                  setLane("house");
                  setSelected(index);
                }}
                onMove={move}
                onRemove={(id) => { void removeRule(id); }}
                onUpdate={update}
                onUpdateWhen={updateWhen}
                onUpdateWhenEntity={updateWhenEntity}
                onBake={bake}
              />
            </article>
          </section>
          {rulesLoaded ? (
            <Suspense fallback={null}>
              <ChangeHistoryCard t={t} kind="policies" onRestored={() => { void loadPolicies(); }} />
            </Suspense>
          ) : null}
        </>
      )}
      {status && <p className="muted">{status}</p>}
    </div>
  );
}
