import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../src/App";
import { wizardMessages } from "../src/i18n/wizard";
import { fakeEngine } from "./support/fakeEngine";
import { storedLlm, storedUi } from "./support/fixtures";
import { renderUi } from "./support/render";

function sseResponse(events: unknown[]): Response {
  const encoder = new TextEncoder();
  const body = new ReadableStream({
    start(controller) {
      for (const ev of events) {
        controller.enqueue(encoder.encode(`data: ${JSON.stringify(ev)}\n\n`));
      }
      controller.close();
    },
  });
  return new Response(body, { headers: { "content-type": "text/event-stream" } });
}

describe("Dual-Engine Lotse conversational onboarding", () => {
  it("runs deterministically offline in Rust without an LLM and applies multi-preference replies", async () => {
    fakeEngine({
      stored: {
        ui: { ...storedUi, wizard_done: false, locale: "en", theme: "dark" },
        llm: { configured: false, enable_thinking: false },
      },
    });
    const { user } = renderUi(<App />);
    const dialog = await screen.findByRole("dialog");

    expect(await within(dialog).findByText(/Rust Deterministic · Offline/i)).toBeInTheDocument();
    expect(await within(dialog).findByText(/I see \d+ devices across \d+ rooms/i)).toBeInTheDocument();

    const input = within(dialog).getByPlaceholderText(/English, dark and Jarvis/i);
    await user.type(input, "Deutsch, hell und Jarvis{enter}");

    const deCopy = wizardMessages("de");
    await waitFor(() =>
      expect(within(dialog).getByRole("heading", { level: 1 })).toHaveTextContent(deCopy.unitsTitle),
    );
    expect(await within(dialog).findByText(/Übernommen:.*DE.*Hell.*jarvis/i)).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("lets the operator pick NLU-Only via quick-reply chip and skips LLM configuration cleanly", async () => {
    const engine = fakeEngine({
      stored: {
        ui: { ...storedUi, wizard_done: false, locale: "en" },
        llm: { configured: false, enable_thinking: false },
      },
    });
    const { user } = renderUi(<App />);
    const dialog = await screen.findByRole("dialog");
    const enCopy = wizardMessages("en");

    await user.click(within(dialog).getByRole("button", { name: "3" }));
    const nluChip = await within(dialog).findByRole("button", { name: /NLU-Only/i });
    await user.click(nluChip);

    await waitFor(() =>
      expect(within(dialog).getByRole("heading", { level: 1 })).toHaveTextContent(enCopy.modeTitle),
    );
    expect(engine.writes("/api/v2/llm/endpoint")).toEqual([]);
  });

  it("upgrades live to Dual-Engine Lotse AI when an LLM is configured and streams free-form answers", async () => {
    const engine = fakeEngine({
      stored: {
        ui: { ...storedUi, wizard_done: false, locale: "en" },
        llm: { ...storedLlm, configured: true },
      },
      routes: {
        "POST /api/v2/policies/trainer/chat": () =>
          sseResponse([
            { type: "delta", text: "Klar! runs smart-home commands offline first " },
            { type: "done", text: "Klar! runs smart-home commands offline first in under 2 ms." },
          ]),
      },
    });
    const { user } = renderUi(<App />);
    const dialog = await screen.findByRole("dialog");

    expect(await within(dialog).findByText(/Dual-Engine · Lotse AI \+ Rust/i)).toBeInTheDocument();

    const input = within(dialog).getByPlaceholderText(/English, dark and Jarvis/i);
    await user.type(input, "Why is NLU-First faster for voice?{enter}");

    expect(
      await within(dialog).findByText(/Klar! runs smart-home commands offline first in under 2 ms\./i),
    ).toBeInTheDocument();
    expect(engine.to("POST /api/v2/policies/trainer/chat")).toHaveLength(1);
  });
});
