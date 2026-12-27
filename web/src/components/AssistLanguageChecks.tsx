import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import type { SearchOption } from "./SearchSelect";

export function toggleAssistLanguage(current: string[], code: string, checked: boolean): string[] {
  if (checked) {
    return current.includes(code) ? current : [...current, code];
  }
  const next = current.filter((item) => item !== code);
  return next.length ? next : current;
}

export function AssistLanguageChecks({
  label,
  hint,
  options,
  selected,
  onChange,
}: {
  label: string;
  hint: string;
  options: SearchOption[];
  selected: string[];
  onChange: (languages: string[]) => void;
}) {
  const chosen = new Set(selected);
  const rows = [
    ...options,
    ...selected
      .filter((code) => !options.some((option) => option.value === code))
      .map((code) => ({ value: code, label: code })),
  ];
  return (
    <Field>
      <FieldLabel>{label}</FieldLabel>
      <FieldDescription>{hint}</FieldDescription>
      <div className="grid max-h-64 gap-2 overflow-auto pr-1">
        {rows.map((option) => {
          const id = `assist-lang-${option.value}`;
          const checked = chosen.has(option.value);
          return (
            <label key={option.value} htmlFor={id} className="flex min-w-0 items-center gap-2 text-sm">
              <Checkbox
                id={id}
                checked={checked}
                onCheckedChange={(next) => onChange(toggleAssistLanguage(selected, option.value, next === true))}
              />
              <span className="min-w-0 truncate">{option.label}</span>
            </label>
          );
        })}
      </div>
    </Field>
  );
}
