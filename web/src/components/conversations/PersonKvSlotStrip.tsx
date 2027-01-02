import { CpuIcon, RotateCcwIcon, SparklesIcon, UsersIcon } from "lucide-react";
import { Button } from "@/components/ui/button";
import type { PersonContextSlotView } from "../../types";

export type SpeakerThreadSummary = {
  id: string;
  name: string;
  color: string;
  count: number;
  slot?: PersonContextSlotView;
};

export function PersonKvSlotStrip({
  locale,
  speakers,
  selectedSpeaker,
  onSelectSpeaker,
  onResetSlot,
  resettingSlot,
}: {
  locale: string;
  speakers: SpeakerThreadSummary[];
  selectedSpeaker: string;
  onSelectSpeaker: (speakerKey: string) => void;
  onResetSlot: (slotKey: string) => void;
  resettingSlot: string | null;
}) {
  const de = locale.toLowerCase().startsWith("de");
  if (speakers.length === 0) return null;

  const warmSlots = speakers.filter((s) => s.slot && (s.slot.kv_cached_tokens > 0 || s.slot.turn_count > 0)).length;

  return (
    <div className="klar-kv-strip" role="region" aria-label={de ? "Personen-Kontext & KV-Slots" : "Per-person context & KV slots"}>
      <div className="klar-kv-strip-head">
        <div className="flex items-center gap-1.5 min-w-0">
          <CpuIcon className="size-3.5 text-primary shrink-0" aria-hidden="true" />
          <span className="text-xs font-semibold text-foreground truncate">
            {de ? "Personen-Kontext & KV-Slots" : "Person Context & KV Slots"}
          </span>
          {warmSlots > 0 ? (
            <span className="klar-kv-live-pill">
              <SparklesIcon className="size-2.5" aria-hidden="true" />
              {warmSlots} {de ? "aktiv" : "warm"}
            </span>
          ) : null}
        </div>
        {selectedSpeaker ? (
          <Button
            type="button"
            size="sm"
            variant="ghost"
            className="h-6 px-2 text-[11px]"
            onClick={() => onSelectSpeaker("")}
          >
            <UsersIcon className="size-3" aria-hidden="true" />
            {de ? "Alle Personen" : "All people"}
          </Button>
        ) : null}
      </div>

      <div className="klar-kv-pills">
        {speakers.map((spk) => {
          const active = selectedSpeaker === spk.id;
          const slot = spk.slot;
          const cached = slot?.kv_cached_tokens ?? 0;
          const prompt = slot?.kv_prompt_tokens ?? 0;
          const hitPct = prompt > 0 && cached > 0 ? Math.min(99, Math.round((cached / prompt) * 100)) : null;
          const busy = Boolean(slot && resettingSlot === slot.slot_key);
          return (
            <div
              key={spk.id}
              className={`klar-kv-pill${active ? " is-active" : ""}${cached > 0 ? " is-warm" : ""}`}
              style={{ "--spk-color": spk.color } as React.CSSProperties}
            >
              <button
                type="button"
                className="klar-kv-pill-main"
                onClick={() => onSelectSpeaker(active ? "" : spk.id)}
                title={
                  slot?.last_topic
                    ? `${spk.name}: ${slot.last_topic}`
                    : de
                      ? `Nach ${spk.name} filtern`
                      : `Filter by ${spk.name}`
                }
              >
                <span className="klar-kv-dot" style={{ background: spk.color }} aria-hidden="true" />
                <span className="klar-kv-name">{spk.name}</span>
                <span className="klar-kv-count mono">{spk.count}</span>
                {cached > 0 ? (
                  <span className="klar-kv-tok mono" title={de ? "Gecachte Prefix-KV-Tokens" : "Cached prefix KV tokens"}>
                    ⚡{cached}
                    {hitPct !== null ? ` · ${hitPct}%` : ""}
                  </span>
                ) : slot && slot.turn_count > 0 ? (
                  <span className="klar-kv-tok mono">
                    {slot.turn_count} {de ? "Kontext" : "ctx"}
                  </span>
                ) : null}
              </button>
              {slot ? (
                <button
                  type="button"
                  className="klar-kv-reset"
                  disabled={busy}
                  onClick={() => onResetSlot(slot.slot_key)}
                  aria-label={de ? `Kontext & KV-Slot für ${spk.name} leeren` : `Reset context & KV slot for ${spk.name}`}
                  title={de ? "Kontext & KV-Slot leeren (neues Thema)" : "Reset context & KV slot (fresh topic)"}
                >
                  <RotateCcwIcon className={`size-3${busy ? " animate-spin" : ""}`} aria-hidden="true" />
                </button>
              ) : null}
            </div>
          );
        })}
      </div>
    </div>
  );
}
