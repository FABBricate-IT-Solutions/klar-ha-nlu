import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { de } from "../src/i18n/de";
import { ConversationsPage } from "../src/pages/ConversationsPage";
import type { ConversationTurn, PersonContextSlotView } from "../src/types";
import { fakeEngine } from "./support/fakeEngine";
import { renderUi } from "./support/render";

function makeTurn(i: number, overrides: Partial<ConversationTurn> = {}): ConversationTurn {
  const now = Date.now();
  return {
    conversation_id: `conv-${i}`,
    ts_ms: now - i * 45_000,
    text: `Testfrage Nummer ${i}`,
    tokens: [],
    decision: i % 3 === 0 ? "chat" : "execute",
    speech: `Antwort Nummer ${i}`,
    confidence: 0.92,
    briefing: false,
    evidence_kinds: [],
    last_names: [],
    speaker_id: i % 2 === 0 ? "lars" : "anna",
    speaker_name: i % 2 === 0 ? "Lars" : "Anna",
    speaker_color: i % 2 === 0 ? "#f97316" : "#06b6d4",
    speaker_score: 0.87,
    ...overrides,
  };
}

describe("Conversations Studio — infinite scroll, condensed rail, KV slots & guarded tools", () => {
  it("renders initial page, loads older turns via button, and quick-jumps past the fold", async () => {
    const scrollSpy = vi.fn();
    Element.prototype.scrollIntoView = scrollSpy;

    const slots: PersonContextSlotView[] = [
      {
        slot_key: "person:lars",
        speaker_id: "lars",
        label: "Lars",
        color: "#f97316",
        turn_count: 4,
        recent_actions: ["Licht Wohnzimmer an"],
        kv_cached_tokens: 312,
        kv_prompt_tokens: 340,
        kv_hits: 3,
        total_turns: 4,
        last_updated_ms: Date.now(),
        last_topic: "Wie hoch ist die Zugspitze?",
      },
    ];
    const engine = fakeEngine({
      routes: {
        "GET /api/v2/llm/kv-slots": { body: slots },
        "DELETE /api/v2/llm/kv-slots/person%3Alars": { body: [] },
      },
    });

    const turns: ConversationTurn[] = Array.from({ length: 34 }, (_, i) =>
      makeTurn(i, i === 0
        ? {
            decision: "chat_data_external",
            kv_slot: "person:lars",
            kv_cached_tokens: 312,
            kv_prompt_tokens: 340,
            tool_calls: [
              { name: "klar.lookup", target: "Zugspitze", verdict: "allow", reason: "read_only_tool", latency_ms: 18 },
              { name: "HassUnlock", target: "Haustür", verdict: "confirm", reason: "risky_action_confirm", latency_ms: 1 },
              { name: "HassCallService", target: "restart", verdict: "deny", reason: "unsafe_arbitrary_service", latency_ms: 1 },
            ],
          }
        : {}),
    );

    const { user } = renderUi(
      <ConversationsPage t={de} locale="de" turns={turns} live onReplay={() => undefined} />,
    );

    // Wait for KV slot strip & guarded tool badges to hydrate.
    await waitFor(() => expect(screen.getByText(/⚡312 · 92%/)).toBeInTheDocument());
    expect(screen.getByText("klar.lookup")).toBeInTheDocument();
    expect(screen.getByText("HassUnlock")).toBeInTheDocument();
    expect(screen.getByText("HassCallService")).toBeInTheDocument();
    expect(screen.getByText(/KV 312 \(92%\)/)).toBeInTheDocument();

    // Only initial PAGE_SIZE (24) cards are mounted in the main timeline; turn 30 is in the left rail only.
    expect(document.querySelector('[data-turn-key^="conv-30-"]')).toBeNull();
    expect(document.querySelector('[data-rail-key^="conv-30-"]')).not.toBeNull();

    // Clicking turn 30 in the condensed left rail expands the infinite-scroll window to include it!
    const railItem30 = document.querySelector<HTMLButtonElement>('[data-rail-key^="conv-30-"]');
    expect(railItem30).not.toBeNull();
    await user.click(railItem30!);
    await waitFor(() => expect(document.querySelector('[data-turn-key^="conv-30-"]')).not.toBeNull());

    // Mobile timeline drawer opens & closes cleanly.
    await user.click(screen.getByRole("button", { name: /Zeitachse/i }));
    expect(screen.getByRole("dialog", { name: /Zeitachse & Schnellsprung/i })).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: "Schließen" })[0]);
    expect(screen.queryByRole("dialog", { name: /Zeitachse & Schnellsprung/i })).not.toBeInTheDocument();

    // Resetting Lars's KV slot hits DELETE /api/v2/llm/kv-slots/person%3Alars.
    await user.click(screen.getByRole("button", { name: /Kontext & KV-Slot für Lars leeren/i }));
    await waitFor(() => expect(engine.to("DELETE /api/v2/llm/kv-slots/person%3Alars")).toHaveLength(1));
  });
});
