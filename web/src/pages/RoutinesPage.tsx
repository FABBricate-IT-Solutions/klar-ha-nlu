import { ArrowRightIcon, PlayIcon, PlusIcon, SparklesIcon, Trash2Icon } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { api, type CustomRule } from "../api";
import { SearchSelect, useHouseCatalog, withCurrent } from "../components/SearchSelect";
import type { Messages } from "../i18n";
import { saveFailMessage, toastSaved, toastSaveFailed } from "../saveToast";
import { useLangOverlay } from "../useLangOverlay";

function isRoutine(rule: CustomRule): boolean {
  const script = rule.slots.entity_id || "";
  return rule.intent === "HassTurnOn" && script.startsWith("script.");
}

function asScript(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return "";
  return trimmed.startsWith("script.") ? trimmed : `script.${trimmed}`;
}

const STARTER_DE = ["Gute Nacht", "Filmabend", "Ich gehe", "Guten Morgen"];
const STARTER_EN = ["Good night", "Movie night", "I'm leaving", "Good morning"];

export function RoutinesPage({ t, locale = "en" }: { t: Messages; locale?: string }) {
  const de = locale.toLowerCase().startsWith("de");
  const { overlay, offline, status, setStatus, replace } = useLangOverlay();
  const rules = overlay?.custom ?? [];
  const language = overlay?.language ?? {};
  const [phrase, setPhrase] = useState("");
  const [script, setScript] = useState("");
  const { scriptOptions } = useHouseCatalog();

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
    const entityId = asScript(script);
    const spoken = phrase.trim();
    if (spoken.length < 2 || !entityId || entityId.split(".").length !== 2) {
      setStatus(t.routineInvalid);
      return;
    }
    if (await persist([...rules, { phrase: spoken, intent: "HassTurnOn", slots: { entity_id: entityId } }], spoken)) {
      setPhrase("");
      setScript("");
    }
  };

  const remove = async (index: number) => {
    await persist(rules.filter((_, row) => row !== index), "remove");
  };

  const routines = rules.map((rule, index) => ({ rule, index })).filter((row) => isRoutine(row.rule));
  const starters = de ? STARTER_DE : STARTER_EN;

  return (
    <section className="grid grid-cols-1 gap-4 lg:grid-cols-12 items-start">
      <Card className="lg:col-span-6 klar-surface-card">
        <CardHeader className="pb-3">
          <CardTitle className="flex items-center gap-2 text-base">
            <PlayIcon className="size-4 text-primary" aria-hidden="true" />
            {t.routines}
          </CardTitle>
          <CardDescription>{t.routineHint}</CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          <div className="flex flex-col gap-2">
            <label htmlFor="klar-routine-phrase" className="m-0 flex items-center gap-2 text-xs font-semibold text-foreground">
              <span className="klar-step-badge">1</span>
              <span>{t.guideRoutinesSay}</span>
            </label>
            <Input
              id="klar-routine-phrase"
              value={phrase}
              onChange={(ev) => setPhrase(ev.target.value)}
              placeholder={t.routinePhraseHint}
            />
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] text-muted-foreground inline-flex items-center gap-1 mr-0.5">
                <SparklesIcon className="size-3 text-primary" aria-hidden="true" />
                {de ? "Beispiele:" : "Examples:"}
              </span>
              {starters.map((sample) => (
                <button
                  key={sample}
                  type="button"
                  className="klar-sample-pill"
                  onClick={() => setPhrase(sample)}
                >
                  {sample}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-col gap-2">
            <label htmlFor="klar-routine-script" className="m-0 flex items-center gap-2 text-xs font-semibold text-foreground">
              <span className="klar-step-badge">2</span>
              <span>{t.guideRoutinesScript}</span>
            </label>
            <SearchSelect
              id="klar-routine-script"
              value={script}
              options={withCurrent(scriptOptions, script.startsWith("script.") ? script : script ? `script.${script}` : "")}
              onChange={setScript}
              placeholder={t.routineScriptHint}
              allowEmpty={false}
            />
            <p className="caption m-0">{t.guideRoutinesScriptHint}</p>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
            <Button type="button" onClick={() => void add()} disabled={!overlay}>
              <PlusIcon className="size-4" />
              {t.addRoutine}
            </Button>
            {status ? <span className="caption m-0">{status}</span> : null}
          </div>
        </CardContent>
      </Card>

      <Card className="lg:col-span-6 klar-surface-card">
        <CardHeader className="pb-3">
          <div className="flex items-center justify-between gap-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <PlayIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
              {de ? "Aktive Routinen" : "Active routines"}
            </CardTitle>
            <span className="chip mono text-xs">{routines.length}</span>
          </div>
          <CardDescription>
            {de ? "Gesprochener Auslöser → Home-Assistant-Skript." : "Spoken trigger → Home Assistant script."}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-2.5">
          {offline ? <p className="muted m-0 text-sm">{t.engineOffline}</p> : null}
          {!offline && routines.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-border/70 bg-muted/10 py-10 px-4 text-center">
              <span className="klar-voice-badge-icon" aria-hidden="true">
                <PlayIcon className="size-4" />
              </span>
              <p className="m-0 text-sm font-medium text-foreground">{t.noRoutines}</p>
              <p className="muted m-0 text-xs max-w-xs">
                {de
                  ? "Wähle links ein Beispiel oder tippe deinen eigenen Satz und verknüpfe ihn mit einem HA-Skript."
                  : "Pick an example on the left or type your own phrase and connect it to an HA script."}
              </p>
            </div>
          ) : null}
          {routines.map(({ rule, index }) => (
            <div key={`${rule.phrase}-${index}`} className="klar-routine-flow">
              <div className="flex flex-wrap items-center gap-2 min-w-0 flex-1">
                <span className="font-medium text-sm text-foreground">„{rule.phrase}“</span>
                <ArrowRightIcon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
                <span className="chip mono text-[11px] truncate">{rule.slots.entity_id}</span>
              </div>
              <Button type="button" variant="ghost" size="icon-sm" aria-label={t.dismiss} onClick={() => void remove(index)}>
                <Trash2Icon className="size-3.5 text-muted-foreground" />
              </Button>
            </div>
          ))}
        </CardContent>
      </Card>
    </section>
  );
}
