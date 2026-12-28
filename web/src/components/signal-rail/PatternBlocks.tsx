import { ArrowLeftIcon, ArrowRightIcon, XIcon } from "lucide-react";
import type { Locale } from "../../types";
import { parsePatternTokens, type ParsedPatternToken } from "./signalRailCopy";

const NUMBER_SLOTS = ["brightness", "temperature", "percentage", "position", "volume_level", "value"] as const;
const ANY_SLOTS = ["item", "summary", "text"] as const;

export function PatternBlockChain({
  phrase,
  locale,
  editable,
  onMove,
  onRemove,
  onChangeSlot,
}: {
  phrase: string;
  locale: Locale;
  editable?: boolean;
  onMove?: (index: number, delta: -1 | 1) => void;
  onRemove?: (index: number) => void;
  onChangeSlot?: (index: number, slot: string) => void;
}) {
  const tokens = parsePatternTokens(phrase);
  const de = locale === "de";

  if (tokens.length === 0) return null;

  return (
    <div className="klar-pchain">
      {tokens.map((token, idx) => (
        <PatternChip
          key={`${token.raw}-${idx}`}
          token={token}
          de={de}
          index={idx}
          total={tokens.length}
          editable={Boolean(editable)}
          onMove={onMove}
          onRemove={onRemove}
          onChangeSlot={onChangeSlot}
        />
      ))}
    </div>
  );
}

function PatternChip({
  token,
  de,
  index,
  total,
  editable,
  onMove,
  onRemove,
  onChangeSlot,
}: {
  token: ParsedPatternToken;
  de: boolean;
  index: number;
  total: number;
  editable: boolean;
  onMove?: (index: number, delta: -1 | 1) => void;
  onRemove?: (index: number) => void;
  onChangeSlot?: (index: number, slot: string) => void;
}) {
  const label = de ? token.labelDe : token.labelEn;
  const slotChoices = token.baseType === "number" ? NUMBER_SLOTS : token.baseType === "any" ? ANY_SLOTS : null;

  return (
    <span className={`klar-pblock is-${token.kind}`}>
      {token.kind === "literal" && token.raw.includes("|") ? (
        <span className="flex items-center gap-1">
          {token.raw.split("|").map((part, pIdx) => (
            <span key={`${part}-${pIdx}`} className="inline-flex items-center gap-1">
              {pIdx > 0 ? <span className="opacity-50 text-[10px]">|</span> : null}
              <span>{part}</span>
            </span>
          ))}
        </span>
      ) : (
        <span>{label}</span>
      )}

      {token.slotArg && !editable ? <span className="klar-pblock-arg">→ {token.slotArg}</span> : null}

      {editable && slotChoices && onChangeSlot ? (
        <select
          className="klar-pblock-select"
          aria-label={de ? "Ziel-Slot" : "Target slot"}
          value={token.slotArg ?? ""}
          onChange={(ev) => onChangeSlot(index, ev.target.value)}
        >
          <option value="">auto</option>
          {slotChoices.map((slot) => (
            <option key={slot} value={slot}>{slot}</option>
          ))}
        </select>
      ) : null}

      {editable ? (
        <span className="klar-pblock-ctrls">
          {index > 0 && onMove ? (
            <button
              type="button"
              className="klar-pblock-btn"
              aria-label={de ? "Nach links" : "Move left"}
              onClick={() => onMove(index, -1)}
            >
              <ArrowLeftIcon className="size-3" />
            </button>
          ) : null}
          {index < total - 1 && onMove ? (
            <button
              type="button"
              className="klar-pblock-btn"
              aria-label={de ? "Nach rechts" : "Move right"}
              onClick={() => onMove(index, 1)}
            >
              <ArrowRightIcon className="size-3" />
            </button>
          ) : null}
          {onRemove ? (
            <button
              type="button"
              className="klar-pblock-btn"
              aria-label={de ? "Entfernen" : "Remove"}
              onClick={() => onRemove(index)}
            >
              <XIcon className="size-3" />
            </button>
          ) : null}
        </span>
      ) : null}
    </span>
  );
}
