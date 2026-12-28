import { useMemo, useState } from "react";
import { Search, X } from "lucide-react";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { languageFlag } from "../i18n/languageFlag";
import type { SearchOption } from "./SearchSelect";

export function toggleAssistLanguage(current: string[], code: string, checked: boolean): string[] {
  if (checked) {
    return current.includes(code) ? current : [...current, code];
  }
  const next = current.filter((item) => item !== code);
  return next.length ? next : current;
}

function matchesPackQuery(option: SearchOption, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return (
    option.label.toLowerCase().includes(needle)
    || option.value.toLowerCase().includes(needle)
    || Boolean(option.hint?.toLowerCase().includes(needle))
  );
}

export function AssistLanguageChecks({
  label,
  hint,
  searchPlaceholder,
  emptyLabel = "—",
  removeLabel = "Remove",
  options,
  selected,
  onChange,
}: {
  label: string;
  hint?: string;
  searchPlaceholder?: string;
  emptyLabel?: string;
  removeLabel?: string;
  options: SearchOption[];
  selected: string[];
  onChange: (languages: string[]) => void;
}) {
  const [query, setQuery] = useState("");
  const chosen = useMemo(() => new Set(selected), [selected]);
  const rows = useMemo(
    () => [
      ...options,
      ...selected
        .filter((code) => !options.some((option) => option.value === code))
        .map((code): SearchOption => ({
          value: code,
          label: code,
          hint: code,
          flag: languageFlag(code),
        })),
    ],
    [options, selected],
  );
  const byValue = useMemo(() => new Map(rows.map((row) => [row.value, row])), [rows]);
  const selectedRows = useMemo(
    () => selected.map((code) => byValue.get(code)).filter((row): row is SearchOption => Boolean(row)),
    [byValue, selected],
  );
  const filtered = useMemo(
    () => rows.filter((option) => matchesPackQuery(option, query)),
    [query, rows],
  );
  const canRemoveChip = selected.length > 1;
  const searchLabel = searchPlaceholder || label;

  return (
    <Field className="pack-picker gap-2.5">
      <div className="flex items-center justify-between gap-3">
        <FieldLabel className="pack-picker-label">{label}</FieldLabel>
        <span
          className="inline-flex items-center rounded-full border border-border bg-secondary px-2 py-0.5 font-mono text-[11px] tabular-nums text-muted-foreground"
          aria-live="polite"
        >
          {selected.length} / {rows.length}
        </span>
      </div>
      {hint ? <FieldDescription>{hint}</FieldDescription> : null}
      {selectedRows.length > 0 ? (
        <div className="flex flex-wrap gap-1.5">
          {selectedRows.map((option) => (
            <span key={option.value} className="pack-pill">
              {option.flag ? (
                <span className="shrink-0 text-sm leading-none" aria-hidden>
                  {option.flag}
                </span>
              ) : null}
              <span className="min-w-0 truncate font-medium">{option.label}</span>
              <span className="shrink-0 font-mono text-[11px] text-muted-foreground">{option.value}</span>
              {canRemoveChip ? (
                <button
                  type="button"
                  className="pack-icon-btn -mr-0.5 size-5 rounded-full"
                  aria-label={`${removeLabel} ${option.label}`}
                  onClick={() => onChange(toggleAssistLanguage(selected, option.value, false))}
                >
                  <X className="size-3.5" aria-hidden />
                </button>
              ) : null}
            </span>
          ))}
        </div>
      ) : null}
      <div className="overflow-hidden rounded-xl border border-border bg-background/60">
        <div className="pack-picker-search relative flex items-center border-b border-border bg-card">
          <Search
            className="pointer-events-none absolute start-3 size-4 text-muted-foreground"
            aria-hidden
          />
          <input
            type="search"
            className="pack-picker-search-input"
            value={query}
            onChange={(ev) => setQuery(ev.target.value)}
            placeholder={searchLabel}
            aria-label={searchLabel}
          />
          {query ? (
            <button
              type="button"
              className="pack-icon-btn absolute end-2 size-6 rounded-md"
              aria-label={removeLabel}
              onClick={() => setQuery("")}
            >
              <X className="size-3.5" aria-hidden />
            </button>
          ) : null}
        </div>
        <div className="max-h-[296px] overflow-y-auto overscroll-contain p-2.5 [scrollbar-width:thin]">
          {filtered.length === 0 ? (
            <div className="py-7 text-center text-sm text-muted-foreground">{emptyLabel}</div>
          ) : (
            <div className="pack-picker-grid">
              {filtered.map((option) => {
                const id = `assist-lang-${option.value}`;
                const checked = chosen.has(option.value);
                return (
                  <label
                    key={option.value}
                    htmlFor={id}
                    className="pack-tile"
                    data-checked={checked ? "true" : "false"}
                  >
                    <Checkbox
                      id={id}
                      checked={checked}
                      aria-label={option.label}
                      onCheckedChange={(next) => onChange(toggleAssistLanguage(selected, option.value, next === true))}
                    />
                    {option.flag ? (
                      <span className="shrink-0 text-lg leading-none" aria-hidden>
                        {option.flag}
                      </span>
                    ) : null}
                    <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <span className="truncate text-sm leading-tight font-medium text-foreground">
                        {option.label}
                      </span>
                      <span className="truncate font-mono text-[11px] leading-tight text-muted-foreground">
                        {option.hint || option.value}
                      </span>
                    </span>
                  </label>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </Field>
  );
}
