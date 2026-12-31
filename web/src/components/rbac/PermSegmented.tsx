import { BanIcon, CheckIcon, CircleDotIcon, ShieldAlertIcon } from "lucide-react";
import type { PermEffect } from "./rbacTypes";

export type TriOrInherit = PermEffect | "inherit";

export function PermSegmented({
  value,
  onChange,
  de,
  allowInherit = false,
  inheritEffect,
  compact = false,
  ariaLabel,
}: {
  value: TriOrInherit;
  onChange: (next: TriOrInherit) => void;
  de: boolean;
  allowInherit?: boolean;
  inheritEffect?: PermEffect;
  compact?: boolean;
  ariaLabel?: string;
}) {
  const options: {
    key: TriOrInherit;
    label: string;
    Icon: typeof CheckIcon;
    activeClass: string;
  }[] = [
    ...(allowInherit
      ? [
          {
            key: "inherit" as const,
            label: de
              ? inheritEffect
                ? `Auto (${inheritEffect === "allow" ? "✓" : inheritEffect === "confirm" ? "?" : "✕"})`
                : "Auto"
              : inheritEffect
                ? `Auto (${inheritEffect === "allow" ? "✓" : inheritEffect === "confirm" ? "?" : "✕"})`
                : "Auto",
            Icon: CircleDotIcon,
            activeClass: "bg-muted text-foreground border-border font-medium",
          },
        ]
      : []),
    {
      key: "allow",
      label: de ? "Erlauben" : "Allow",
      Icon: CheckIcon,
      activeClass: "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 border-emerald-500/40 font-medium",
    },
    {
      key: "confirm",
      label: de ? "Bestätigen" : "Confirm",
      Icon: ShieldAlertIcon,
      activeClass: "bg-amber-500/15 text-amber-600 dark:text-amber-400 border-amber-500/40 font-medium",
    },
    {
      key: "deny",
      label: de ? "Verbieten" : "Deny",
      Icon: BanIcon,
      activeClass: "bg-rose-500/15 text-rose-600 dark:text-rose-400 border-rose-500/40 font-medium",
    },
  ];

  return (
    <div
      role="radiogroup"
      aria-label={ariaLabel}
      className="inline-flex flex-wrap items-center rounded-lg border border-border/80 bg-background/70 p-0.5 gap-0.5"
    >
      {options.map(({ key, label, Icon, activeClass }) => {
        const active = value === key;
        return (
          <button
            key={key}
            type="button"
            role="radio"
            aria-checked={active}
            onClick={() => onChange(key)}
            className={`inline-flex items-center gap-1 rounded-md border transition-colors cursor-pointer ${
              compact ? "px-2 py-1 text-[11px]" : "px-2.5 py-1 text-xs"
            } ${
              active
                ? activeClass
                : "border-transparent text-muted-foreground hover:text-foreground hover:bg-muted/50"
            }`}
          >
            <Icon className="size-3 shrink-0" aria-hidden="true" />
            <span>{label}</span>
          </button>
        );
      })}
    </div>
  );
}
