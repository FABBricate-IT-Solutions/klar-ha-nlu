import { BlocksIcon, GlobeIcon, PlusIcon, SparklesIcon, Trash2Icon } from "lucide-react";
import { useState } from "react";
import type { Locale } from "../../types";
import { PatternBlockChain } from "./PatternBlocks";
import {
  PATTERN_PALETTE,
  PATTERN_PRESETS,
  parsePatternTokens,
  serializePatternTokens,
  signalRailCopy,
  type PaletteItem,
} from "./signalRailCopy";

export function PatternBuilder({
  locale,
  phrase,
  onPhraseChange,
  onPickPreset,
}: {
  locale: Locale;
  phrase: string;
  onPhraseChange: (next: string) => void;
  onPickPreset: (phrase: string, intent: string) => void;
}) {
  const copy = signalRailCopy(locale);
  const de = locale === "de";
  const [wordDraft, setWordDraft] = useState("");
  const tokens = parsePatternTokens(phrase);

  const appendRaw = (raw: string) => {
    const clean = raw.trim();
    if (!clean) return;
    const next = phrase.trim() ? `${phrase.trim()} ${clean}` : clean;
    onPhraseChange(next);
  };

  const addWord = () => {
    const clean = wordDraft.trim().replace(/\s+/g, " ");
    if (!clean) return;
    appendRaw(clean);
    setWordDraft("");
  };

  const moveBlock = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= tokens.length) return;
    const next = [...tokens];
    const [picked] = next.splice(index, 1);
    next.splice(target, 0, picked);
    onPhraseChange(serializePatternTokens(next));
  };

  const removeBlock = (index: number) => {
    const next = tokens.filter((_, idx) => idx !== index);
    onPhraseChange(serializePatternTokens(next));
  };

  const changeSlot = (index: number, slot: string) => {
    const next = tokens.map((tok, idx) => {
      if (idx !== index || !tok.baseType) return tok;
      const raw = slot ? `{${tok.baseType}:${slot}}` : `{${tok.baseType}}`;
      return { ...tok, raw, slotArg: slot || undefined };
    });
    onPhraseChange(serializePatternTokens(next));
  };

  const groups: { key: PaletteItem["group"]; title: string }[] = [
    { key: "verbs", title: copy.groupVerbs },
    { key: "home", title: copy.groupHome },
    { key: "values", title: copy.groupValues },
  ];

  return (
    <section className="klar-rail-stage mb-4" aria-label={copy.builderTitle}>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex flex-wrap items-center gap-2 mb-1">
            <span className="klar-step-badge">1</span>
            <span className="klar-kicker flex items-center gap-1.5">
              <BlocksIcon className="size-3.5 text-primary" aria-hidden="true" />
              {copy.builderTitle}
            </span>
            <span className="chip flex items-center gap-1">
              <GlobeIcon className="size-3" />
              {de ? "67 Sprachen" : "67 languages"}
            </span>
          </div>
          <p className="muted text-xs m-0">{copy.builderSub}</p>
        </div>
        {tokens.length > 0 ? (
          <button type="button" className="klar-mini-btn" onClick={() => onPhraseChange("")}>
            <Trash2Icon className="size-3.5" />
            {copy.clearRail}
          </button>
        ) : null}
      </div>

      {/* Starter presets */}
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="klar-kicker mr-1 flex items-center gap-1">
          <SparklesIcon className="size-3 text-primary" />
          {copy.presetsLabel}:
        </span>
        {PATTERN_PRESETS.map((preset) => (
          <button
            key={preset.id}
            type="button"
            className="klar-sample-pill"
            onClick={() => onPickPreset(preset.phrase, preset.intent)}
          >
            {de ? preset.labelDe : preset.labelEn}
          </button>
        ))}
      </div>

      {/* Active visual pattern rail */}
      <div className="klar-builder-canvas">
        {tokens.length > 0 ? (
          <PatternBlockChain
            phrase={phrase}
            locale={locale}
            editable
            onMove={moveBlock}
            onRemove={removeBlock}
            onChangeSlot={changeSlot}
          />
        ) : (
          <p className="text-xs text-muted-foreground m-0">{copy.railEmpty}</p>
        )}
      </div>

      {/* Add literal word / synonym */}
      <div className="flex flex-wrap items-center gap-2">
        <input
          className="flex-1 min-w-[200px]"
          value={wordDraft}
          onChange={(ev) => setWordDraft(ev.target.value)}
          onKeyDown={(ev) => {
            if (ev.key === "Enter") {
              ev.preventDefault();
              addWord();
            }
          }}
          placeholder={copy.wordPlaceholder}
          aria-label={copy.wordPlaceholder}
        />
        <button type="button" className="klar-mini-btn is-primary" onClick={addWord} disabled={!wordDraft.trim()}>
          <PlusIcon className="size-3.5" />
          {copy.addWord}
        </button>
      </div>

      {/* Concept & slot palette */}
      <div className="klar-palette-grid">
        {groups.map((group) => (
          <div key={group.key} className="klar-palette-group">
            <span className="klar-kicker">{group.title}</span>
            <div className="flex flex-wrap gap-1.5 mt-1.5">
              {PATTERN_PALETTE.filter((item) => item.group === group.key).map((item) => (
                <button
                  key={item.raw}
                  type="button"
                  className={`klar-pblock-add is-${item.kind}`}
                  title={de ? item.hintDe : item.hintEn}
                  onClick={() => appendRaw(item.raw)}
                >
                  <PlusIcon className="size-3 opacity-70" />
                  <span>{de ? item.labelDe : item.labelEn}</span>
                </button>
              ))}
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}
