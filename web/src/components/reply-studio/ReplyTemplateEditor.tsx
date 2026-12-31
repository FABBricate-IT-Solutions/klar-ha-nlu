import { ArrowLeftIcon, ArrowRightIcon, PlusIcon, SparklesIcon, Trash2Icon, Volume2Icon, XIcon } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../../api";
import type { SpeechPreviewOut } from "../../types";
import {
  parseReplyTokens,
  presetsForContext,
  REPLY_PLACEHOLDERS,
  replyStudioCopy,
  serializeReplyTokens,
  type PlaceholderGroup,
} from "./replyStudioCopy";

export type ReplyPreviewContext = {
  intent?: string;
  domain?: string;
  entity_id?: string;
  area?: string;
  floor?: string;
  language?: string;
  speaker?: string;
  utterance?: string;
};

export function ReplyTemplateEditor({
  locale,
  template,
  onChange,
  context,
  fallbackBefore,
}: {
  locale: string;
  template: string;
  onChange: (next: string) => void;
  context: ReplyPreviewContext;
  fallbackBefore?: string;
}) {
  const copy = replyStudioCopy(locale);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const [preview, setPreview] = useState<SpeechPreviewOut | null>(null);
  const [previewBusy, setPreviewBusy] = useState(false);

  const tokens = useMemo(() => parseReplyTokens(template), [template]);
  const presets = useMemo(() => presetsForContext(context.intent, context.domain), [context.intent, context.domain]);

  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      setPreviewBusy(true);
      void api
        .previewSpeechTemplate({
          template,
          intent: context.intent || "HassGetState",
          domain: context.domain || undefined,
          entity_id: context.entity_id || undefined,
          area: context.area || undefined,
          floor: context.floor || undefined,
          language: context.language || (copy.de ? "de" : "en"),
          speaker: context.speaker || undefined,
          utterance: context.utterance || undefined,
        })
        .then((res) => {
          if (active) setPreview(res);
        })
        .catch(() => {
          if (active) setPreview(null);
        })
        .finally(() => {
          if (active) setPreviewBusy(false);
        });
    }, 140);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [
    template,
    context.intent,
    context.domain,
    context.entity_id,
    context.area,
    context.floor,
    context.language,
    context.speaker,
    context.utterance,
    copy.de,
  ]);

  const insertToken = (tokenStr: string) => {
    const el = textareaRef.current;
    if (el && typeof el.selectionStart === "number" && typeof el.selectionEnd === "number") {
      const start = el.selectionStart;
      const end = el.selectionEnd;
      const before = template.slice(0, start);
      const after = template.slice(end);
      const needLeadingSpace = before.length > 0 && !/\s$/.test(before);
      const needTrailingSpace = after.length > 0 && !/^[\s.,!?;:]/.test(after);
      const inserted = `${needLeadingSpace ? " " : ""}${tokenStr}${needTrailingSpace ? " " : ""}`;
      const next = `${before}${inserted}${after}`;
      onChange(next);
      window.requestAnimationFrame(() => {
        el.focus();
        const pos = start + inserted.length;
        el.setSelectionRange(pos, pos);
      });
      return;
    }
    const clean = template.trim();
    onChange(clean ? `${clean} ${tokenStr}` : tokenStr);
  };

  const moveBlock = (index: number, delta: -1 | 1) => {
    const target = index + delta;
    if (target < 0 || target >= tokens.length) return;
    const next = [...tokens];
    const [picked] = next.splice(index, 1);
    next.splice(target, 0, picked!);
    onChange(serializeReplyTokens(next));
  };

  const removeBlock = (index: number) => {
    onChange(serializeReplyTokens(tokens.filter((_, idx) => idx !== index)));
  };

  const groups: { key: PlaceholderGroup; title: string }[] = [
    { key: "place", title: copy.groupPlace },
    { key: "values", title: copy.groupValues },
    { key: "context", title: copy.groupContext },
  ];

  const liveMap = preview?.placeholders ?? {};
  const beforeLine = preview?.default_speech || fallbackBefore || "—";
  const afterLine = template.trim() ? preview?.speech || template : beforeLine;

  return (
    <div className="grid gap-3 min-w-0">
      {/* Contextual starter presets */}
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="klar-kicker mr-1 flex items-center gap-1">
          <SparklesIcon className="size-3 text-primary" aria-hidden="true" />
          {copy.presets}:
        </span>
        {presets.map((preset) => (
          <button
            key={preset.id}
            type="button"
            className="klar-sample-pill"
            onClick={() => onChange(copy.de ? preset.templateDe : preset.templateEn)}
          >
            {copy.de ? preset.labelDe : preset.labelEn}
          </button>
        ))}
      </div>

      {/* Visual block chain (No-Code chips) */}
      <div className="klar-builder-canvas">
        <div className="flex items-start justify-between gap-2">
          {tokens.length > 0 ? (
            <div className="klar-pchain flex-1 min-w-0">
              {tokens.map((tok, idx) => {
                const chipClass =
                  tok.kind === "home"
                    ? "is-entity"
                    : tok.kind === "value"
                      ? "is-value"
                      : tok.kind === "context"
                        ? "is-verb"
                        : "is-literal";
                const sampleVal = tok.key ? liveMap[tok.key] : undefined;
                return (
                  <span key={`${tok.raw}-${idx}`} className={`klar-pblock ${chipClass}`}>
                    <span>{copy.de ? tok.labelDe : tok.labelEn}</span>
                    {tok.key && sampleVal ? (
                      <span className="klar-pblock-arg">· {sampleVal}</span>
                    ) : null}
                    <span className="klar-pblock-ctrls">
                      {idx > 0 ? (
                        <button
                          type="button"
                          className="klar-pblock-btn"
                          aria-label={copy.de ? "Nach links" : "Move left"}
                          onClick={() => moveBlock(idx, -1)}
                        >
                          <ArrowLeftIcon className="size-3" />
                        </button>
                      ) : null}
                      {idx < tokens.length - 1 ? (
                        <button
                          type="button"
                          className="klar-pblock-btn"
                          aria-label={copy.de ? "Nach rechts" : "Move right"}
                          onClick={() => moveBlock(idx, 1)}
                        >
                          <ArrowRightIcon className="size-3" />
                        </button>
                      ) : null}
                      <button
                        type="button"
                        className="klar-pblock-btn"
                        aria-label={copy.de ? "Entfernen" : "Remove"}
                        onClick={() => removeBlock(idx)}
                      >
                        <XIcon className="size-3" />
                      </button>
                    </span>
                  </span>
                );
              })}
            </div>
          ) : (
            <p className="text-xs text-muted-foreground m-0">{copy.templatePlaceholder}</p>
          )}
          {template.trim() ? (
            <button type="button" className="klar-mini-btn shrink-0" onClick={() => onChange("")}>
              <Trash2Icon className="size-3.5" />
              {copy.clear}
            </button>
          ) : null}
        </div>
      </div>

      {/* Direct editable template input */}
      <div className="min-w-0">
        <label htmlFor="klar-reply-template-input" className="text-xs font-medium text-muted-foreground block mb-1">
          {copy.templateInputLabel}
        </label>
        <textarea
          ref={textareaRef}
          id="klar-reply-template-input"
          rows={2}
          maxLength={400}
          className="w-full min-w-0"
          placeholder={copy.templatePlaceholder}
          value={template}
          onChange={(ev) => onChange(ev.target.value)}
        />
      </div>

      {/* Clickable placeholder palette with live resolved values */}
      <div className="klar-palette-grid">
        {groups.map((group) => (
          <div key={group.key} className="klar-palette-group">
            <span className="klar-kicker">{group.title}</span>
            <div className="flex flex-wrap gap-1.5 mt-1.5">
              {REPLY_PLACEHOLDERS.filter((item) => item.group === group.key).map((item) => {
                const chipClass =
                  item.kind === "home" ? "is-entity" : item.kind === "value" ? "is-value" : "is-verb";
                const sample = liveMap[item.key];
                return (
                  <button
                    key={item.key}
                    type="button"
                    className={`klar-pblock-add ${chipClass}`}
                    title={`${item.token} — ${copy.de ? item.hintDe : item.hintEn}`}
                    onClick={() => insertToken(item.token)}
                  >
                    <PlusIcon className="size-3 opacity-70" />
                    <span>{copy.de ? item.labelDe : item.labelEn}</span>
                    {sample ? <span className="opacity-70 font-mono text-[10px]">· {sample}</span> : null}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </div>

      {/* Live Preview comparing default vs custom schema */}
      <div className="rounded-lg border border-border bg-muted/30 p-3 grid gap-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="klar-kicker flex items-center gap-1.5">
            <Volume2Icon className="size-3.5 text-primary" aria-hidden="true" />
            {copy.previewTitle}
          </span>
          {preview?.sample_entity_name ? (
            <span className="chip text-[10px] mono">
              {copy.previewSample}: {preview.sample_entity_name}
            </span>
          ) : null}
        </div>
        <div className="grid gap-1.5 text-xs">
          <div className="flex flex-col gap-0.5">
            <span className="text-[10px] uppercase tracking-wider text-muted-foreground">{copy.previewBefore}</span>
            <span className="text-muted-foreground break-words">{beforeLine}</span>
          </div>
          <div className="flex flex-col gap-0.5 pt-1 border-t border-border/60">
            <span className="text-[10px] uppercase tracking-wider text-primary font-medium">{copy.previewAfter}</span>
            <span className="text-sm font-medium text-foreground break-words">
              {previewBusy && !preview ? copy.previewLoading : afterLine}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
