import { ActivityIcon, AudioLinesIcon, CpuIcon, FlaskConicalIcon, KeyRoundIcon, MessageSquareIcon, MicIcon, SaveIcon, SettingsIcon, ShieldIcon, SparklesIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { useScrollableTabRail } from "@/components/ui/useScrollableTabRail";
import { api, download, getToken, setToken, type LanguagePack } from "../api";
import { JournalRetentionCard } from "../components/JournalRetentionCard";
import { LlmSettingsCard } from "../components/LlmSettingsCard";
import { SettingsBackupCard } from "../components/SettingsBackupCard";
import {
  SettingsEngineSection,
  SettingsJournalSection,
  SettingsLanguagesSection,
  SettingsVoiceSection,
} from "../components/SettingsSections";
import { doctorCopy } from "../doctorCopy";
import { type Messages } from "../i18n";
import { sameJson, syncDraftWhenClean } from "../lib/resourceStore";
import { toastSaved, toastSaveFailed } from "../saveToast";
import { settingsViews } from "../routes";
import type { BundleList, Dashboard, Locale, Settings, SettingsView, Theme } from "../types";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";

const ParsePage = lazy(async () => {
  const mod = await import("./ParsePage");
  return { default: mod.ParsePage };
});

const DoctorCard = lazy(async () => {
  const mod = await import("../components/DoctorCard");
  return { default: mod.DoctorCard };
});

const ChangeHistoryCard = lazy(async () => {
  const mod = await import("../components/ChangeHistoryCard");
  return { default: mod.ChangeHistoryCard };
});

const VoiceSettingsTab = lazy(async () => {
  const mod = await import("../components/voice/VoiceSettingsTab");
  return { default: mod.VoiceSettingsTab };
});

const RbacSettingsTab = lazy(async () => {
  const mod = await import("../components/rbac/RbacSettingsTab");
  return { default: mod.RbacSettingsTab };
});

function readTheme(theme?: Theme): Theme {
  if (theme === "light" || theme === "dark") return theme;
  return document.documentElement.dataset.theme === "light" ? "light" : "dark";
}

function settingsLabel(t: Messages, locale: string, view: SettingsView): string {
  switch (view) {
    case "llm":
      return t.settingsNavLlm;
    case "voice":
      return locale.toLowerCase().startsWith("de") ? "Persönlichkeit" : "Personality";
    case "klar_voice":
      return "Klar Voice";
    case "access":
      return t.settingsNavAccess;
    case "languages":
      return t.settingsNavLanguages;
    case "engine":
      return t.settingsNavEngine;
    case "lab":
      return t.lab;
    case "doctor":
      return doctorCopy(locale).nav;
    case "backup":
      return t.settingsNavBackup;
    default: {
      const _never: never = view;
      return _never;
    }
  }
}

function settingsHint(t: Messages, locale: string, view: SettingsView): string {
  switch (view) {
    case "llm":
      return t.llmHint;
    case "voice":
      return t.voiceHint;
    case "klar_voice":
      return locale.toLowerCase().startsWith("de")
        ? "ONNX-Sprachmodelle, Upstream-STT, Home-Assistant-Bridge, Schwellwerte & Audio-Aufbewahrung."
        : "ONNX voice models, upstream STT backend, Home Assistant bridge, thresholds & audio retention.";
    case "access":
      return t.settingsAccessHint;
    case "languages":
      return t.assistLanguagesHint;
    case "engine":
      return t.missHint;
    case "lab":
      return t.labGuide;
    case "doctor":
      return doctorCopy(locale).hint;
    case "backup":
      return t.journalHint;
    default: {
      const _never: never = view;
      return _never;
    }
  }
}

const settingsIcons: Record<SettingsView, typeof SparklesIcon> = {
  llm: SparklesIcon,
  voice: MicIcon,
  klar_voice: AudioLinesIcon,
  access: KeyRoundIcon,
  languages: MessageSquareIcon,
  engine: CpuIcon,
  lab: FlaskConicalIcon,
  doctor: ActivityIcon,
  backup: ShieldIcon,
};

export function SettingsPage({
  t,
  locale,
  onLocale,
  settings,
  loaded,
  onSettings,
  onTokenApplied,
  onReplayWizard,
  onRestored,
  theme,
  onTheme,
  settingsView,
  onSettingsView,
  labReplayText,
  labParseLanguage,
  dashboard,
}: {
  t: Messages;
  locale: Locale;
  onLocale: (locale: Locale) => void;
  settings: Settings;
  /** False until the engine's settings were read; `settings` then holds placeholders only. */
  loaded: boolean;
  /** Persist the saved settings in the app chrome (badges). Draft edits stay local until Save. */
  onSettings: (s: Settings) => void;
  /** The write token changed; everything that failed to load should be read again. */
  onTokenApplied: () => void;
  onReplayWizard?: () => void;
  /** Backup restore finished: reload UI state so the next navigation does not overwrite it. */
  onRestored?: () => void;
  theme?: Theme;
  onTheme?: (theme: Theme) => void;
  settingsView: SettingsView;
  onSettingsView: (view: SettingsView) => void;
  labReplayText?: string;
  labParseLanguage?: string;
  dashboard?: Dashboard | null;
}) {
  const [bundle, setBundle] = useState<BundleList | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);
  const [token, setTokenValue] = useState(getToken());
  const [picked, setPicked] = useState<Theme>(() => readTheme(theme));
  const [packs, setPacks] = useState<LanguagePack[]>([]);
  const [llmEpoch, setLlmEpoch] = useState(0);
  const [llmReady, setLlmReady] = useState(false);
  const [saving, setSaving] = useState(false);
  const [backupTab, setBackupTab] = useState<"backup" | "retention">("backup");
  const [draft, setDraft] = useState(settings);
  const [dirty, setDirty] = useState(false);
  const view = settingsView;
  const subnavRef = useRef<HTMLElement | null>(null);
  useScrollableTabRail(subnavRef, view);
  // Derive the shown value so a clean page tracks the saved props without an effect.
  const shown = syncDraftWhenClean(settings, draft, dirty);
  const showDirty = loaded && dirty && !sameJson(shown, settings);
  const refresh = () => api.bundle().then(setBundle).catch(() => undefined);
  const loadExtras = () => {
    refresh();
    // `all=true` so the languages view can show tier badges and filter by the draft switch.
    api.languages(true).then(setPacks).catch(() => undefined);
    api.llmEndpoint().then((next) => setLlmReady(Boolean(next.configured))).catch(() => undefined);
  };
  useEffect(loadExtras, []);
  useEffect(() => {
    if (theme === "light" || theme === "dark") setPicked(theme);
  }, [theme]);
  const editDraft = (next: Settings) => {
    setDraft(next);
    setDirty(true);
  };
  const save = async (next = shown) => {
    if (!loaded) return;
    setSaving(true);
    try {
      const saved = await api.saveSettings(next);
      setDraft(saved);
      setDirty(false);
      onSettings(saved);
      refresh();
      toastSaved(t);
    } catch (err) {
      toastSaveFailed(t, err, "settings");
    } finally {
      setSaving(false);
    }
  };
  const discard = () => {
    setDirty(false);
  };
  const applyToken = () => {
    setToken(token);
    loadExtras();
    onTokenApplied();
  };
  const clear = async () => {
    await api.clearBundle();
    refresh();
    setConfirmClear(false);
  };
  const setTheme = (next: Theme) => {
    setPicked(next);
    document.documentElement.dataset.theme = next;
    document.documentElement.classList.toggle("dark", next !== "light");
    try {
      localStorage.setItem("klar_theme", next);
    } catch {
      /* private mode */
    }
    onTheme?.(next);
  };
  const afterRestore = () => {
    setLlmEpoch((epoch) => epoch + 1);
    // Discard local edits: the restored engine state is the new truth.
    void api.settings().then((next) => {
      setDraft(next);
      setDirty(false);
      onSettings(next);
    }).catch(() => undefined);
    onRestored?.();
  };
  return (
    <div className="page flex min-w-0 flex-col gap-4 overflow-x-clip">
      <section className="klar-settings-hero">
        <div className="flex flex-col gap-1.5 min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <SettingsIcon className="size-4" />
            </span>
            <h1 className="m-0">{t.settings}</h1>
            {loaded ? (
              <span className="chip text-xs">
                {shown.languages.length === 0
                  ? (locale.startsWith("de") ? "Alle Sprachen" : "All languages")
                  : shown.languages.join(", ")}
              </span>
            ) : null}
            {llmReady ? (
              <span className="chip inline-flex items-center gap-1.5 text-xs">
                <span className="size-1.5 rounded-full bg-emerald-500" aria-hidden="true" />
                LLM
              </span>
            ) : null}
          </div>
          <p className="muted m-0 text-sm">{settingsHint(t, locale, view)}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2 shrink-0">
          <Button variant="outline" size="sm" type="button" onClick={() => onReplayWizard?.()}>
            {t.setupReplay}
          </Button>
          {/* LLM, Klar Voice, Access & Lab have their own actions; Doctor is read-only (U-24 / 6.6). */}
          {view === "llm" || view === "doctor" || view === "klar_voice" || view === "access" || view === "lab" ? null : (
            <Button type="button" size="sm" disabled={saving || !loaded} onClick={() => void save()}>{t.save}</Button>
          )}
        </div>
      </section>
      {showDirty ? (
        <div className="klar-dirty-bar" role="status">
          <strong className="text-xs">{t.unsavedChanges}</strong>
          <div className="flex items-center gap-2 shrink-0">
            <Button type="button" size="sm" variant="ghost" disabled={saving} onClick={discard}>{t.discardChanges}</Button>
            <Button type="button" size="sm" variant="default" disabled={saving || !loaded} onClick={() => void save()}>
              <SaveIcon className="size-3.5" />
              {t.saveNow}
            </Button>
          </div>
        </div>
      ) : null}
      <nav ref={subnavRef} className="subnav mb-0" aria-label={t.settings}>
        {settingsViews.map((item) => {
          const Icon = settingsIcons[item];
          return (
            <button
              key={item}
              type="button"
              className={view === item ? "active" : ""}
              aria-current={view === item ? "page" : undefined}
              onClick={() => onSettingsView(item)}
            >
              <Icon className="size-3.5" aria-hidden="true" />
              {settingsLabel(t, locale, item)}
            </button>
          );
        })}
      </nav>
      {view === "llm" ? <LlmSettingsCard key={llmEpoch} t={t} locale={locale} /> : null}
      {view === "voice" && loaded ? (
        <SettingsVoiceSection t={t} settings={shown} onSettings={editDraft} locale={locale} llmReady={llmReady} />
      ) : null}
      {view === "klar_voice" ? (
        <Suspense fallback={null}>
          <VoiceSettingsTab locale={locale} />
        </Suspense>
      ) : null}
      {view === "access" ? (
        <Suspense fallback={null}>
          <RbacSettingsTab t={t} locale={locale} />
        </Suspense>
      ) : null}
      {view === "languages" && loaded ? (
        <SettingsLanguagesSection
          t={t}
          locale={locale}
          onLocale={onLocale}
          settings={shown}
          onSettings={editDraft}
          packs={packs}
        />
      ) : null}
      {view === "engine" ? (
        <>
          <SettingsEngineSection
            t={t}
            locale={locale}
            settings={shown}
            loaded={loaded}
            onSettings={editDraft}
            token={token}
            onToken={setTokenValue}
            onApplyToken={applyToken}
            theme={picked}
            onTheme={setTheme}
          />
          {loaded ? (
            <Suspense fallback={null}>
              <ChangeHistoryCard
                t={t}
                kind="settings"
                onRestored={() => {
                  api.settings().then(onSettings).catch(() => undefined);
                }}
              />
            </Suspense>
          ) : null}
        </>
      ) : null}
      {view === "lab" ? (
        <div className="[&>.page]:w-full [&>.page]:p-0">
          <Suspense fallback={null}>
            <ParsePage
              t={t}
              locale={locale}
              replayText={labReplayText || ""}
              parseLanguage={labParseLanguage || locale}
              settings={shown}
              rooms={dashboard?.rooms || []}
              embedded
            />
          </Suspense>
        </div>
      ) : null}
      {view === "doctor" ? (
        <Suspense fallback={null}>
          <DoctorCard t={t} locale={locale} />
        </Suspense>
      ) : null}
      {view === "backup" ? (
        <div className="flex min-w-0 flex-col gap-4">
          <div className="klar-segmented" role="tablist" aria-label={t.settingsNavBackup}>
            <button
              type="button"
              role="tab"
              aria-selected={backupTab === "backup"}
              className={backupTab === "backup" ? "is-active" : ""}
              onClick={() => setBackupTab("backup")}
            >
              <ShieldIcon className="size-3.5" />
              {locale.toLowerCase().startsWith("de") ? "Sicherung & Wiederherstellung" : "Backup & Restore"}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={backupTab === "retention"}
              className={backupTab === "retention" ? "is-active" : ""}
              onClick={() => setBackupTab("retention")}
            >
              <ActivityIcon className="size-3.5" />
              {locale.toLowerCase().startsWith("de") ? "Aufbewahrung & Support-Bundle" : "Retention & Support Bundle"}
            </button>
          </div>
          {backupTab === "backup" ? (
            <SettingsBackupCard t={t} onSettings={onSettings} onRestored={afterRestore} />
          ) : (
            <div className="flex min-w-0 flex-col gap-4">
              {loaded ? (
                <JournalRetentionCard locale={locale} settings={shown} onSettings={editDraft} />
              ) : null}
              {loaded ? <SettingsJournalSection
                t={t}
                settings={shown}
                bundle={bundle}
                onToggle={editDraft}
                onDownloadDataset={() => download("/api/bundle/dataset", "klar-assist-dataset.yaml")}
                onDownloadProtocol={() => download("/api/bundle/protocol", "klar-support-bundle.jsonl")}
                onClear={() => setConfirmClear(true)}
              /> : null}
            </div>
          )}
        </div>
      ) : null}
      <AlertDialog open={confirmClear} onOpenChange={setConfirmClear}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.clearAll}</AlertDialogTitle>
            <AlertDialogDescription>{t.journalHint}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.cancel}</AlertDialogCancel>
            <AlertDialogAction onClick={() => void clear()}>{t.clearAll}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
