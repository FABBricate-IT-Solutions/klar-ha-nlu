import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ConversationTimelineRow } from "../src/components/ConversationTimelineRow";
import { parseReplyTokens, presetsForContext, serializeReplyTokens } from "../src/components/reply-studio/replyStudioCopy";
import { de } from "../src/i18n/de";
import type { ConversationTurn } from "../src/types";

function sampleTurn(overrides: Partial<ConversationTurn> = {}): ConversationTurn {
  return {
    conversation_id: "conv-1",
    ts_ms: 1_767_182_400_000,
    text: "Wie ist die Heizung im Wohnzimmer eingestellt?",
    tokens: ["wie", "ist", "die", "heizung", "im", "wohnzimmer", "eingestellt"],
    decision: "execute",
    speech: "Heizung Wohnzimmer auf 24 Grad Celsius.",
    confidence: 0.96,
    briefing: false,
    evidence_kinds: ["exact"],
    last_names: ["HassGetState"],
    entity_ids: ["climate.wohnzimmer_heizung"],
    intent: "HassGetState",
    domain: "climate",
    area: "wohnzimmer",
    ...overrides,
  };
}

describe("No-Code Reply Studio", () => {
  it("parses and serializes reply placeholder templates cleanly", () => {
    const raw = "Im {area} steht {name} auf {setpoint} {unit}.";
    const tokens = parseReplyTokens(raw);
    expect(tokens.map((tok) => tok.raw)).toEqual(["Im", "{area}", "steht", "{name}", "auf", "{setpoint}", "{unit}", "."]);
    expect(tokens.find((tok) => tok.raw === "{setpoint}")?.kind).toBe("value");
    expect(tokens.find((tok) => tok.raw === "{area}")?.kind).toBe("home");
    expect(serializeReplyTokens(tokens)).toBe("Im {area} steht {name} auf {setpoint} {unit}.");
  });

  it("picks contextual presets for climate conversations", () => {
    const presets = presetsForContext("HassClimateGetTemperature", "climate");
    expect(presets.some((p) => p.id === "climate-both")).toBe(true);
    expect(presets.some((p) => p.id === "climate-current-short")).toBe(true);
  });

  it("renders the Customize reply button on executed conversation rows", () => {
    const onFormatReply = vi.fn();
    const turn = sampleTurn();
    render(
      <ConversationTimelineRow
        item={{ key: "turn:1", ts_ms: turn.ts_ms, turn }}
        t={de}
        locale="de"
        expanded={false}
        voicePeople={[]}
        onToggleAudio={vi.fn()}
        onOpenWhy={vi.fn()}
        onFormatReply={onFormatReply}
        onReplay={vi.fn()}
        onVoiceChanged={vi.fn()}
      />,
    );
    const btn = screen.getByRole("button", { name: "Antwort anpassen" });
    fireEvent.click(btn);
    expect(onFormatReply).toHaveBeenCalledWith(turn);
  });
});
