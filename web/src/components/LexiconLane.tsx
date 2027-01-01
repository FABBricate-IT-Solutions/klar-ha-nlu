import { BookOpenIcon, ShieldAlertIcon } from "lucide-react";
import { useState } from "react";
import { api, type LangOverlay } from "../api";
import { OriginChip } from "./OriginChip";
import { LEXICON_PATH_META, lexiconPathLabel } from "./signal-rail/signalRailCopy";
import { fill, type Messages } from "../i18n";
import { saveFailMessage, toastSaved, toastSaveFailed } from "../saveToast";
import type { LanguageOverlay, Locale, PolicyRule } from "../types";

function patchSet(language: LanguageOverlay | undefined, path: string, token: string, op: "add" | "remove"): LanguageOverlay {
  const sets = { ...(language?.sets || {}) };
  const current = sets[path] || { add: [], remove: [] };
  const add = (current.add || []).filter((item) => item !== token);
  const remove = (current.remove || []).filter((item) => item !== token);
  if (op === "add") {
    add.push(token);
  } else {
    remove.push(token);
  }
  sets[path] = { add, remove };
  return { sets };
}

function seedIsOn(house: PolicyRule[], id: string): boolean {
  const override = house.find((rule) => rule.id === id);
  return override ? override.enabled : true;
}

function toggleSeed(house: PolicyRule[], seed: PolicyRule, enabled: boolean): PolicyRule[] {
  const without = house.filter((rule) => rule.id !== seed.id);
  if (enabled) {
    return without;
  }
  return [...without, { ...seed, enabled: false }];
}

export function LexiconLane({
  t,
  locale = "en",
  overlay,
  seeds,
  house,
  selectedSeed,
  onSelectSeed,
  onSaved,
  onHouse,
  onStatus,
  houseLoaded = true,
}: {
  t: Messages;
  locale?: Locale;
  overlay: LangOverlay | null;
  seeds: PolicyRule[];
  house: PolicyRule[];
  selectedSeed?: string;
  onSelectSeed?: (id: string) => void;
  onSaved: (next: LangOverlay) => void;
  onHouse: (next: PolicyRule[]) => void;
  onStatus: (status: string) => void;
  /** False while the house rules are not loaded: a seed toggle would save an empty rule list. */
  houseLoaded?: boolean;
}) {
  const [path, setPath] = useState("nouns.media_nouns");
  const [token, setToken] = useState("");
  const lexiconRows = Object.entries(overlay?.language?.sets || {}).flatMap(([setPath, delta]) => {
    const rows: { path: string; op: string; token: string }[] = [];
    for (const word of delta.add || []) rows.push({ path: setPath, op: "+", token: word });
    for (const word of delta.remove || []) rows.push({ path: setPath, op: "−", token: word });
    return rows;
  });
  const overlayTitle = lexiconRows.length
    ? fill(t.lexiconOverlayPlus, { count: String(lexiconRows.length) })
    : t.lexiconOverlay;

  // Only the lexicon is sent. The phrase list belongs to the Phrases and Routines views; this
  // lane's copy of it can be stale, so sending it would undo what was added there.
  const persist = async (language: LanguageOverlay, label: string) => {
    const saved = await api.saveLangOverlay({ language, label });
    onSaved(saved);
    toastSaved(t);
    onStatus(t.saveOk);
  };

  const apply = async (op: "add" | "remove") => {
    const nextToken = token.trim();
    const nextPath = path.trim();
    if (!overlay || !nextToken || !nextPath) return;
    try {
      await persist(patchSet(overlay.language, nextPath, nextToken, op), `lexicon-${op}`);
      setToken("");
    } catch (err) {
      toastSaveFailed(t, err);
      onStatus(saveFailMessage(t, err));
    }
  };

  const activeCategoryLabel = lexiconPathLabel(path, locale);

  return (
    <>
      <div className="policy-lane-head">
        <div className="flex items-center gap-2 min-w-0">
          <BookOpenIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
          <h2>{t.laneLanguage}</h2>
        </div>
        <OriginChip t={t} origin="seed" />
      </div>
      <div className="lane-body">
        <div className="klar-subblock">
          <div className="flex items-center justify-between gap-2">
            <h3 className="m-0">{overlayTitle}</h3>
            {activeCategoryLabel !== path ? (
              <span className="chip text-[11px]">{activeCategoryLabel}</span>
            ) : null}
          </div>
          {lexiconRows.length === 0 ? (
            <p className="muted text-xs m-0">{t.lexiconEmpty}</p>
          ) : (
            <div className="klar-lexicon-chips">
              {lexiconRows.map((row) => (
                <span
                  className={`chip klar-lexicon-chip${row.op === "+" ? " is-add" : " is-remove"}`}
                  key={`${row.path}-${row.op}-${row.token}`}
                >
                  {row.op === "+"
                    ? `+ ${row.token} → ${lexiconPathLabel(row.path, locale)}`
                    : `− ${row.token} ← ${lexiconPathLabel(row.path, locale)}`}
                </span>
              ))}
            </div>
          )}
          <div className="klar-lexicon-form">
            <div>
              <label>{t.lexiconPath}</label>
              <input
                list="lexicon-paths"
                value={path}
                onChange={(ev) => setPath(ev.target.value)}
                onClick={(ev) => ev.stopPropagation()}
              />
              <datalist id="lexicon-paths">
                {LEXICON_PATH_META.map((item) => (
                  <option key={item.path} value={item.path}>
                    {locale === "de" ? item.labelDe : item.labelEn}
                  </option>
                ))}
              </datalist>
            </div>
            <div>
              <label>{t.lexiconToken}</label>
              <input value={token} onChange={(ev) => setToken(ev.target.value)} onClick={(ev) => ev.stopPropagation()} />
            </div>
          </div>
          <div className="row" style={{ marginTop: 8 }}>
            <button
              className="secondary"
              type="button"
              disabled={!overlay}
              onClick={(ev) => {
                ev.stopPropagation();
                void apply("add");
              }}
            >
              {t.lexiconAdd}
            </button>
            <button
              className="ghost"
              type="button"
              disabled={!overlay}
              onClick={(ev) => {
                ev.stopPropagation();
                void apply("remove");
              }}
            >
              {t.lexiconRemove}
            </button>
          </div>
        </div>

        <div className="klar-subblock">
          <div className="flex items-center gap-2">
            <ShieldAlertIcon className="size-3.5 text-amber-400 shrink-0" aria-hidden="true" />
            <h3 className="m-0">{t.governSeed}</h3>
          </div>
          {seeds.length === 0 && <p className="muted text-xs m-0">{t.governEmpty}</p>}
          <div className="klar-seed-list">
            {seeds.map((seed) => {
              const enabled = seedIsOn(house, seed.id);
              return (
                <div
                  className={`lane-row klar-seed-card${selectedSeed === seed.id ? " active" : ""}`}
                  key={seed.id}
                  onClick={(ev) => {
                    ev.stopPropagation();
                    onSelectSeed?.(seed.id);
                  }}
                >
                  <label
                    className="row match-toggle"
                    data-checked={enabled ? "true" : "false"}
                    onClick={(ev) => ev.stopPropagation()}
                  >
                    <input
                      type="checkbox"
                      checked={enabled}
                      disabled={!houseLoaded}
                      onChange={(ev) => onHouse(toggleSeed(house, seed, ev.target.checked))}
                    />
                    {enabled ? t.seedOn : t.seedOff}
                  </label>
                  <div className="min-w-0 flex-1">
                    {seed.label ? <div className="text-xs font-semibold truncate">{seed.label}</div> : null}
                    <strong className="mono text-[11px] opacity-80 block truncate">{seed.id}</strong>
                  </div>
                  <span className="chip intent">{seed.effect}</span>
                </div>
              );
            })}
          </div>
          {seeds.length > 0 && <p className="caption m-0">{t.governEmpty}</p>}
        </div>
      </div>
    </>
  );
}
