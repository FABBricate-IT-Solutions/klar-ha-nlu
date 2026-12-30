import { PlayIcon } from "lucide-react";
import { useState } from "react";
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

export function RoutinesPage({ t }: { t: Messages }) {
  const { overlay, offline, status, setStatus, replace } = useLangOverlay();
  const rules = overlay?.custom ?? [];
  const language = overlay?.language ?? {};
  const [phrase, setPhrase] = useState("");
  const [script, setScript] = useState("");
  const { scriptOptions } = useHouseCatalog();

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
    const entityId = asScript(script);
    const spoken = phrase.trim();
    if (spoken.length < 2 || !entityId || entityId.split(".").length !== 2) {
      setStatus(t.routineInvalid);
      return;
    }
    // Clear the form only after the engine accepts the save.
    if (await persist([...rules, { phrase: spoken, intent: "HassTurnOn", slots: { entity_id: entityId } }], spoken)) {
      setPhrase("");
      setScript("");
    }
  };

  const remove = async (index: number) => {
    await persist(rules.filter((_, row) => row !== index), "remove");
  };

  const routines = rules.map((rule, index) => ({ rule, index })).filter((row) => isRoutine(row.rule));

  return (
    <section className="grid two">
      <div className="card">
        <h2>{t.routines}</h2>
        <p className="muted">{t.routineHint}</p>
        <label htmlFor="klar-routine-phrase">{t.guideRoutinesSay}</label>
        <input id="klar-routine-phrase" value={phrase} onChange={(ev) => setPhrase(ev.target.value)} placeholder={t.routinePhraseHint} />
        <label htmlFor="klar-routine-script">{t.guideRoutinesScript}</label>
        <SearchSelect
          id="klar-routine-script"
          value={script}
          options={withCurrent(scriptOptions, script.startsWith("script.") ? script : script ? `script.${script}` : "")}
          onChange={setScript}
          placeholder={t.routineScriptHint}
          allowEmpty={false}
        />
        <div className="row" style={{ marginTop: 12 }}>
          <button className="primary" type="button" onClick={() => void add()} disabled={!overlay}>{t.addRoutine}</button>
        </div>
        {status && <p className="caption">{status}</p>}
      </div>
      <div className="card flex flex-col justify-center">
        {offline && <p className="muted">{t.engineOffline}</p>}
        {!offline && routines.length === 0 && (
          <div className="flex flex-col items-center justify-center gap-2 py-8 text-center">
            <span className="klar-voice-badge-icon" aria-hidden="true">
              <PlayIcon className="size-4" />
            </span>
            <p className="muted m-0 text-sm">{t.noRoutines}</p>
          </div>
        )}
        {routines.map(({ rule, index }) => (
          <div className="list-row" key={`${rule.phrase}-${index}`} style={{ borderBottom: "1px solid var(--line)", padding: "8px 0" }}>
            <div>
              <strong>{rule.phrase}</strong>
              <p className="mono">{rule.slots.entity_id}</p>
            </div>
            <button className="ghost danger" onClick={() => remove(index)}>{t.dismiss}</button>
          </div>
        ))}
      </div>
    </section>
  );
}
