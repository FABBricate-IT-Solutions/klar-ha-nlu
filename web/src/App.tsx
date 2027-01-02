import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import { api, type VoiceHealthSummary } from "./api";
import { AppHeader } from "./components/AppHeader";
import { Drawer } from "./components/common";
import { TrainerDock } from "./components/TrainerDock";
import { RegressionUpdateDialog } from "./components/RegressionUpdateDialog";
import { assistParseLanguage, chromeLocale, dictionaries, ensureLocale, isRtl, type Messages } from "./i18n";
import { mergeJournalTurn } from "./lib/journalLive";
import { DashboardPage } from "./pages/Dashboard";
import { defaultSettings, defaultUi } from "./appDefaults";
import { applyRoute, asHouseView, asRulesView, asSettingsView, asTab, asVoiceView, hrefFor, parseHash } from "./routes";
import type { ConversationTurn, Dashboard, Settings, Tab, Theme, TrainerPageContext, UiState } from "./types";
import { Button } from "@/components/ui/button";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";

const TEACH_HEARD_KEY = "klar_teach_heard";

/** Wizard + non-home pages stay out of the first paint (U-20). */
const Wizard = lazy(async () => {
  const mod = await import("./pages/Wizard");
  return { default: mod.Wizard };
});

const CommandPalette = lazy(async () => {
  const mod = await import("./components/CommandPalette");
  return { default: mod.CommandPalette };
});

const VoicePage = lazy(async () => {
  const mod = await import("./pages/VoicePage");
  return { default: mod.VoicePage };
});

const ConversationsPage = lazy(async () => {
  const mod = await import("./pages/ConversationsPage");
  return { default: mod.ConversationsPage };
});

const RulesPage = lazy(async () => {
  const mod = await import("./pages/RulesPage");
  return { default: mod.RulesPage };
});

const HousePage = lazy(async () => {
  const mod = await import("./pages/HousePage");
  return { default: mod.HousePage };
});

const SettingsPage = lazy(async () => {
  const mod = await import("./pages/SettingsPage");
  return { default: mod.SettingsPage };
});

type Loaded = { settings: boolean; ui: boolean; dashboard: boolean };

const THEME_KEY = "klar_theme";

function asTheme(value: string | undefined): Theme {
  return value === "light" ? "light" : "dark";
}

function readStoredTheme(): Theme | undefined {
  try {
    const value = localStorage.getItem(THEME_KEY);
    return value === "light" || value === "dark" ? value : undefined;
  } catch {
    return undefined;
  }
}

function writeStoredTheme(theme: Theme) {
  try {
    localStorage.setItem(THEME_KEY, theme);
  } catch {
    return;
  }
}

function buildPageContext(ui: UiState, inspectId: string): TrainerPageContext {
  const subview = ui.tab === "voice"
    ? ui.voice_view
    : ui.tab === "house"
      ? ui.house_view
      : ui.tab === "rules"
        ? ui.rules_view
        : ui.tab === "settings"
          ? ui.settings_view
          : undefined;
  return {
    tab: ui.tab,
    subview,
    entity_id: ui.tab === "house" && inspectId ? inspectId : undefined,
  };
}

export function App() {
  const [ui, setUi] = useState<UiState>(defaultUi);
  const [settings, setSettings] = useState<Settings>(defaultSettings);
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);
  const [journal, setJournal] = useState<ConversationTurn[] | null>(null);
  const [journalLive, setJournalLive] = useState(false);
  const [confirmApply, setConfirmApply] = useState(false);
  const [replayText, setReplayText] = useState("");
  const [error, setError] = useState("");
  const [wizardNotice, setWizardNotice] = useState("");
  const uiLoaded = useRef(false);
  const uiSaveGen = useRef(0);
  const suppressUiSave = useRef(false);
  const [loaded, setLoaded] = useState<Loaded>({ settings: false, ui: false, dashboard: false });
  const [inspectId, setInspectId] = useState("");
  const [booted, setBooted] = useState(false);
  const [navOpen, setNavOpen] = useState(false);
  const [trainerOpen, setTrainerOpen] = useState(false);
  const [quickOpen, setQuickOpen] = useState(false);
  const [buildId, setBuildId] = useState("");
  const [voiceHealth, setVoiceHealth] = useState<VoiceHealthSummary | null>(null);
  const locale = chromeLocale(ui.locale);
  const [t, setT] = useState<Messages>(() => dictionaries[locale] || dictionaries.en);
  const theme = ui.theme || "dark";

  useEffect(() => {
    let live = true;
    void ensureLocale(locale).then((messages) => {
      if (live) setT(messages);
    });
    return () => {
      live = false;
    };
  }, [locale]);

  const applyUi = useCallback((nextUi: UiState, keepRoute = true) => {
    const route = keepRoute ? parseHash(window.location.hash) : null;
    setUi(applyRoute({
      ...defaultUi,
      ...nextUi,
      locale: chromeLocale(nextUi.locale),
      locale_set: Boolean(nextUi.locale_set),
      tab: asTab(nextUi.tab),
      voice_view: asVoiceView(nextUi.voice_view),
      house_view: asHouseView(nextUi.house_view),
      rules_view: asRulesView(nextUi.rules_view),
      settings_view: asSettingsView(nextUi.settings_view),
      theme: asTheme(readStoredTheme() || nextUi.theme),
      wizard_done: Boolean(nextUi.wizard_done),
    }, route || { tab: asTab(nextUi.tab) }));
    if (route?.entity_id) setInspectId(route.entity_id);
    uiLoaded.current = true;
  }, []);

  const refresh = useCallback(async () => {
    const failures: unknown[] = [];
    const take = <T,>(key: keyof Loaded, request: Promise<T>, apply: (value: T) => void) =>
      request.then((value) => {
        apply(value);
        setLoaded((prev) => ({ ...prev, [key]: true }));
      }).catch((err: unknown) => {
        failures.push(err);
      });
    await Promise.all([
      take("settings", api.settings(), (next) => setSettings({ ...defaultSettings, ...next })),
      take("dashboard", api.dashboard(), setDashboard),
      uiLoaded.current ? undefined : take("ui", api.ui(), (next) => applyUi(next)),
    ]);
    setError(failures.length ? (failures[0] instanceof Error ? failures[0].message : String(failures[0])) : "");
  }, [applyUi]);

  const reloadAfterRestore = useCallback(async () => {
    suppressUiSave.current = true;
    try {
      const [nextSettings, nextUi] = await Promise.all([api.settings(), api.ui()]);
      setSettings({ ...defaultSettings, ...nextSettings });
      setLoaded((prev) => ({ ...prev, settings: true, ui: true }));
      applyUi(nextUi, true);
    } catch {
      /* restore already reported its own toast */
    } finally {
      window.setTimeout(() => {
        suppressUiSave.current = false;
      }, 500);
    }
  }, [applyUi]);

  useEffect(() => {
    (async () => {
      await refresh();
      api.health().then((health) => {
        const sha = (health.sha || "dev").slice(0, 7);
        setBuildId(`${health.version} · ${sha}`);
        if (health.voice) setVoiceHealth(health.voice);
      }).catch(() => undefined);
      if (uiLoaded.current) {
        api.conversations().then(setJournal).catch(() => undefined);
      } else {
        const route = parseHash(window.location.hash);
        if (route) setUi((prev) => applyRoute(prev, route));
      }
      setBooted(true);
    })();
  }, [refresh]);

  useEffect(() => {
    if (!booted) return;
    const tick = () => {
      api.dashboard().then(setDashboard).catch(() => undefined);
    };
    const timer = window.setInterval(tick, 15_000);
    const ctrl = new AbortController();
    let reconnectTimer: number | null = null;
    let attempt = 0;
    let hadDisconnect = false;

    const connectLive = () => {
      if (ctrl.signal.aborted) return;
      api
        .journalLive((event) => {
          attempt = 0;
          setJournalLive(true);
          if (hadDisconnect) {
            hadDisconnect = false;
            api.conversations().then(setJournal).catch(() => undefined);
          }
          setJournal((prev) => mergeJournalTurn(Array.isArray(prev) ? prev : [], event.turn));
        }, ctrl.signal)
        .then(() => {
          if (ctrl.signal.aborted) return;
          hadDisconnect = true;
          setJournalLive(false);
          const delay = Math.min(15_000, 1000 * Math.pow(2, attempt++));
          reconnectTimer = window.setTimeout(connectLive, delay);
        })
        .catch(() => {
          if (ctrl.signal.aborted) return;
          hadDisconnect = true;
          setJournalLive(false);
          const delay = Math.min(15_000, 1000 * Math.pow(2, attempt++));
          reconnectTimer = window.setTimeout(connectLive, delay);
        });
    };

    connectLive();
    return () => {
      window.clearInterval(timer);
      if (reconnectTimer !== null) window.clearTimeout(reconnectTimer);
      ctrl.abort();
    };
  }, [booted]);

  useEffect(() => {
    if (!uiLoaded.current || suppressUiSave.current) return;
    const gen = ++uiSaveGen.current;
    const timer = window.setTimeout(() => {
      api.saveUi({
        ...ui,
        locale: ui.locale_set ? locale : "",
        locale_set: Boolean(ui.locale_set),
      }).then(() => {
        if (gen !== uiSaveGen.current) return;
      }).catch(() => {
        if (gen !== uiSaveGen.current) return;
        toast.error(t.uiSaveFail);
      });
    }, 350);
    return () => window.clearTimeout(timer);
  }, [ui, locale, t.uiSaveFail]);

  useEffect(() => {
    document.documentElement.lang = locale;
    document.documentElement.dir = isRtl(locale) ? "rtl" : "ltr";
    document.documentElement.dataset.theme = theme;
    document.documentElement.classList.toggle("dark", theme !== "light");
  }, [locale, theme]);

  useEffect(() => {
    if (!booted) return;
    const next = hrefFor(ui.tab, ui, ui.tab === "house" ? (inspectId || undefined) : undefined);
    if (window.location.hash === next) return;
    history.replaceState(null, "", `${window.location.pathname}${window.location.search}${next}`);
  }, [booted, ui.tab, ui.voice_view, ui.house_view, ui.rules_view, ui.settings_view, inspectId]);

  useEffect(() => {
    const onHash = () => {
      const route = parseHash(window.location.hash);
      if (!route) return;
      setUi((prev) => applyRoute(prev, route));
      setInspectId(route.entity_id || "");
    };
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "k") {
        ev.preventDefault();
        setQuickOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    const onLotse = (event: Event) => {
      const tool = (event as CustomEvent<{ tool?: string }>).detail?.tool;
      api.ui()
        .then((nextUi) => {
          setUi((prev) => {
            const fromApi = asTheme(nextUi.theme);
            const nextTheme = tool === "apply_ui" ? fromApi : asTheme(readStoredTheme() || prev.theme);
            if (tool === "apply_ui") writeStoredTheme(fromApi);
            return {
              ...prev,
              theme: nextTheme,
              locale: nextUi.locale_set ? chromeLocale(nextUi.locale) : prev.locale,
              locale_set: Boolean(nextUi.locale_set) || prev.locale_set,
            };
          });
        })
        .catch(() => undefined);
      void refresh();
      api.conversations().then(setJournal).catch(() => undefined);
    };
    window.addEventListener("klar-lotse-applied", onLotse);
    return () => window.removeEventListener("klar-lotse-applied", onLotse);
  }, [refresh]);

  const applyCandidates = useMemo(
    () =>
      dashboard?.assignment.filter((row) => {
        const suggestion = row.suggested_area;
        if (!suggestion || suggestion.score < 3) return false;
        if (row.area === suggestion.area_id) return false;
        if (row.confidence === "high") return false;
        if (ui.dismissed.includes(row.entity_id)) return false;
        return true;
      }) || [],
    [dashboard, ui.dismissed],
  );

  const pageContext = useMemo(() => buildPageContext(ui, inspectId), [ui, inspectId]);

  const go = (tab: Tab, extra: Partial<Pick<UiState, "voice_view" | "house_view" | "rules_view" | "settings_view">> = {}) => {
    setUi((prev) => ({ ...prev, tab, ...extra }));
  };
  const teach = (heard: string) => {
    const phrase = heard.trim();
    if (phrase) {
      try {
        sessionStorage.setItem(TEACH_HEARD_KEY, phrase);
      } catch {
        // private mode
      }
    }
    go("rules", { rules_view: "sentences" });
  };
  const replay = (text: string) => {
    setReplayText(text);
    go("settings", { settings_view: "lab" });
  };
  const apply = async () => {
    setConfirmApply(false);
    try {
      const out = await api.applySuggestions();
      setUi((prev) => ({ ...prev, last_apply: out.rows }));
      void refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };
  const undo = async () => {
    try {
      await api.undoApply();
      setUi((prev) => ({ ...prev, last_apply: [] }));
      void refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };
  const finishWizard = () => {
    const next = {
      ...ui,
      wizard_done: true,
      locale: ui.locale_set ? locale : "",
      locale_set: Boolean(ui.locale_set),
    };
    void api.saveUi(next).then(() => {
      setWizardNotice("");
      setUi((prev) => ({ ...prev, wizard_done: true }));
    }).catch(() => {
      const german = locale === "de" || locale.startsWith("de-");
      setWizardNotice(
        german
          ? "Nicht gespeichert. Dieselbe Zeichenkette als Token in der Klar-NLU-App setzen, die App neu starten, den Wert hier unter Einstellungen einfügen und in der Integration unter Write-Token. Ohne das kommt dieser Dialog bei jedem Öffnen wieder."
          : "Not saved. Set the same string as the token on the Klar NLU App, restart the App, paste it here under Settings, and into the integration Write token. Until that matches, this screen comes back every time you open the App.",
      );
    });
  };
  const replayWizard = () => {
    setWizardNotice("");
    setUi((prev) => ({ ...prev, wizard_done: false }));
  };
  const persistHouse = (next: UiState) => {
    setUi((prev) => ({
      ...prev,
      ...next,
      tab: prev.tab,
      locale: prev.locale,
      wizard_done: prev.wizard_done,
      house_view: asHouseView(next.house_view ?? prev.house_view),
      rules_view: prev.rules_view,
      settings_view: prev.settings_view,
      theme: prev.theme,
    }));
  };
  const setTheme = (next: Theme) => {
    writeStoredTheme(next);
    setUi((prev) => ({ ...prev, theme: next }));
  };

  return (
    <TooltipProvider>
      <div className="app-shell" data-theme={theme} data-trainer={trainerOpen ? "open" : "closed"}>
        <div className="app-main">
          <AppHeader
            ui={ui}
            dashboard={dashboard}
            locale={locale}
            theme={theme}
            buildId={buildId}
            booted={booted}
            navOpen={navOpen}
            trainerOpen={trainerOpen}
            t={t}
            onNavOpenChange={setNavOpen}
            onTrainerOpenChange={setTrainerOpen}
            onOpenQuick={() => setQuickOpen(true)}
            onToggleTheme={() => setTheme(theme === "light" ? "dark" : "light")}
            onGo={go}
          />
          <div className="app-body">
            {error && <div className="page"><div className="card danger">{error}</div></div>}
            {wizardNotice && ui.wizard_done ? <div className="page"><div className="card danger">{wizardNotice}</div></div> : null}
            {!dashboard && !error && (ui.tab === "home" || ui.tab === "house") && (
              <div className="page"><div className="card">{t.loading}</div></div>
            )}
            {dashboard && ui.tab === "home" && (
              <DashboardPage
                data={dashboard}
                t={t}
                locale={locale}
                dismissed={ui.dismissed}
                onReplay={replay}
                onApply={() => setConfirmApply(true)}
                onOpenCalibrate={() => go("house", { house_view: "calibrate" })}
                onOpenGraph={() => go("house", { house_view: "graph" })}
                onOpenVoice={() => go("voice", { voice_view: "people" })}
                onOpenVoicePeople={() => go("voice", { voice_view: "people" })}
                onOpenVoiceSatellites={() => go("voice", { voice_view: "satellites" })}
                onOpenVoiceSettings={() => go("settings", { settings_view: "klar_voice" })}
                onOpenConversations={() => go("conversations")}
                voiceHealth={voiceHealth}
                canApply={applyCandidates.length > 0}
                onTeach={teach}
                lastTurn={Array.isArray(journal) ? journal.at(-1) ?? null : undefined}
                journalTurns={Array.isArray(journal) ? journal : undefined}
                live={journalLive}
                parseLanguage={assistParseLanguage(settings.languages, locale)}
              />
            )}
            {ui.tab === "voice" && (
              <Suspense fallback={<div className="page"><div className="card">{t.loading}</div></div>}>
                <VoicePage
                  locale={locale}
                  voiceView={asVoiceView(ui.voice_view)}
                  onVoiceView={(view) => go("voice", { voice_view: view })}
                  onOpenVoiceSettings={() => go("settings", { settings_view: "klar_voice" })}
                />
              </Suspense>
            )}
            {ui.tab === "conversations" && (
              <Suspense fallback={<div className="page"><div className="card">{t.loading}</div></div>}>
                <ConversationsPage
                  t={t}
                  locale={locale}
                  turns={journal}
                  live={journalLive}
                  onReplay={replay}
                  onTeach={teach}
                  onRefresh={() => {
                    api.conversations().then(setJournal).catch(() => undefined);
                  }}
                />
              </Suspense>
            )}
            {ui.tab === "rules" && (
              <Suspense fallback={<div className="page"><div className="card">{t.loading}</div></div>}>
                <RulesPage
                  t={t}
                  locale={locale}
                  personality={settings.personality}
                  languages={settings.languages}
                  rulesView={asRulesView(ui.rules_view)}
                  onRulesView={(view) => setUi((prev) => ({ ...prev, rules_view: view }))}
                />
              </Suspense>
            )}
            {dashboard && ui.tab === "house" && (
              <Suspense fallback={<div className="page"><div className="card">{t.loading}</div></div>}>
                <HousePage
                  data={dashboard}
                  ui={ui}
                  t={t}
                  locale={locale}
                  onUi={persistHouse}
                  onInspect={(row) => setInspectId(row?.entity_id || "")}
                  onRefresh={refresh}
                  onApply={() => setConfirmApply(true)}
                  houseView={asHouseView(ui.house_view)}
                  onHouseView={(view) => go("house", { house_view: view })}
                  inspectId={inspectId || undefined}
                />
              </Suspense>
            )}
            {ui.tab === "settings" && (
              <Suspense fallback={<div className="page"><div className="card">{t.loading}</div></div>}>
                <SettingsPage
                  t={t}
                  locale={locale}
                  onLocale={(next) => setUi((prev) => ({ ...prev, locale: next, locale_set: true }))}
                  settings={settings}
                  loaded={loaded.settings}
                  onSettings={(next) => {
                    setSettings(next);
                    api.conversations().then(setJournal).catch(() => undefined);
                  }}
                  onTokenApplied={() => void refresh()}
                  onReplayWizard={replayWizard}
                  onRestored={() => void reloadAfterRestore()}
                  settingsView={asSettingsView(ui.settings_view)}
                  onSettingsView={(view) => go("settings", { settings_view: view })}
                  theme={theme}
                  onTheme={setTheme}
                  labReplayText={replayText}
                  labParseLanguage={assistParseLanguage(settings.languages, locale)}
                  dashboard={dashboard}
                />
              </Suspense>
            )}
          </div>
        </div>

        {booted && loaded.settings && loaded.ui && loaded.dashboard && !ui.wizard_done && (
          <Suspense fallback={null}>
            <Wizard
              open
              locale={locale}
              onLocale={(next) => setUi((prev) => ({ ...prev, locale: next, locale_set: true }))}
              theme={theme}
              onTheme={setTheme}
              leftover={dashboard?.counts.leftover ?? 0}
              entityIds={dashboard?.assignment.map((row) => row.entity_id)}
              chrome={t}
              settings={settings}
              onSettings={setSettings}
              onDone={finishWizard}
              onClose={() => setUi((prev) => ({ ...prev, wizard_done: true }))}
              notice={wizardNotice}
            />
          </Suspense>
        )}

        {confirmApply && (
          <Drawer title={t.confirmApply} onClose={() => setConfirmApply(false)} closeLabel={t.close}>
            {applyCandidates.map((row) => <p key={row.entity_id}>{row.name} → {row.suggested_area?.name}</p>)}
            <div className="flex flex-wrap gap-2">
              <Button type="button" onClick={() => void apply()}>{t.apply}</Button>
              <Button variant="outline" type="button" onClick={() => setConfirmApply(false)}>{t.cancel}</Button>
            </div>
            {ui.last_apply.length > 0 && <Button variant="ghost" type="button" onClick={() => void undo()}>{t.undo}</Button>}
          </Drawer>
        )}
      </div>
      {booted ? (
        <TrainerDock
          open={trainerOpen}
          onOpenChange={setTrainerOpen}
          t={t}
          language={locale}
          pageContext={pageContext}
          leftoverCount={dashboard?.counts.leftover ?? 0}
        />
      ) : null}
      {quickOpen ? (
        <Suspense fallback={null}>
          <CommandPalette
            open={quickOpen}
            onClose={() => setQuickOpen(false)}
            t={t}
            locale={locale}
            parseLanguage={assistParseLanguage(settings.languages, locale) || locale}
            theme={theme}
            onGo={go}
            onReplay={replay}
            onToggleTheme={() => setTheme(theme === "light" ? "dark" : "light")}
            onOpenLotse={() => setTrainerOpen(true)}
          />
        </Suspense>
      ) : null}
      <RegressionUpdateDialog active={booted} t={t} />
      <Toaster theme={theme} position="top-center" closeButton />
    </TooltipProvider>
  );
}
