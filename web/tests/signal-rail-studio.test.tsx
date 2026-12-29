import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { en } from "../src/i18n/en";
import { CustomPage } from "../src/pages/CustomPage";
import { RulesPage } from "../src/pages/RulesPage";
import { fakeEngine } from "./support/fakeEngine";
import { renderUi } from "./support/render";

describe("visual signal-rail studio & no-code pattern builder", () => {
  it("renders the 5-stage signal rail, filters matcher phases, toggles controls, and traces live", async () => {
    const engine = fakeEngine({
      routes: {
        "GET /api/v2/policies/catalog": {
          body: {
            matches: [
              { id: "media", precedence: 3, summary_key: "match.media" },
              { id: "area_command", precedence: 8, summary_key: "match.area_command" },
            ],
            seeds: [],
          },
        },
        "POST /api/v2/policies/evaluate": {
          body: {
            outcome: {
              decision: { type: "execute" },
              speech: "Turned on the kitchen light.",
              plan: { steps: [{ intent: { name: "HassTurnOn", slots: [{ name: "area", value: "kitchen" }] } }] },
              policy_trace: { match: { id: "area_command", score: 0.96, origin: "engine" }, band: "execute" },
              trace: { stages: [{ name: "parse", duration_us: 450 }] },
            },
            warnings: [],
          },
        },
      },
    });
    const { user } = renderUi(
      <RulesPage t={en} locale="en" personality="default" languages={["en"]} rulesView="policies" />,
    );

    expect(await screen.findByText(/visual signal-rail/i)).toBeInTheDocument();
    expect(await screen.findByText(/room command/i)).toBeInTheDocument();

    // Filter to specialists phase
    await user.click(screen.getByRole("tab", { name: /^specialists$/i }));
    expect(screen.getByText(/media & volume/i)).toBeInTheDocument();
    expect(screen.queryByText(/room command/i)).not.toBeInTheDocument();

    // Toggle media matcher off via visual card button
    const toggleBtn = screen.getByRole("button", { name: /toggle matcher: media/i });
    expect(toggleBtn).toHaveAttribute("aria-pressed", "true");
    await user.click(toggleBtn);
    expect(toggleBtn).toHaveAttribute("aria-pressed", "false");

    // Dirty banner appears with discard + save actions and no duplicate legacy MatchLane
    expect(screen.getByText(en.unsavedChanges)).toBeInTheDocument();
    expect(screen.queryByText(en.laneMatchEngine)).not.toBeInTheDocument();
    expect(screen.queryByText(en.evaluator)).not.toBeInTheDocument();

    // Discard restores clean state
    await user.click(screen.getByRole("button", { name: en.discardChanges }));
    expect(screen.queryByText(en.unsavedChanges)).not.toBeInTheDocument();
    expect(toggleBtn).toHaveAttribute("aria-pressed", "true");

    // Run live X-Ray trace
    const xray = screen.getByLabelText(/send a sentence through the signal-rail/i);
    await user.type(xray, "turn on kitchen light");
    await user.click(screen.getByRole("button", { name: /trace live/i }));

    await waitFor(() => expect(engine.to("POST /api/v2/policies/evaluate").length).toBeGreaterThanOrEqual(1));
  });

  it("localizes German rail badges cleanly with zero hardcoded English strings", async () => {
    fakeEngine({
      routes: {
        "GET /api/v2/policies/catalog": {
          body: { matches: [{ id: "media", precedence: 3, summary_key: "match.media" }], seeds: [] },
        },
        "GET /api/v2/policies": {
          body: { policies: [], speech_bank: { entries: [] }, match_controls: [] },
        },
      },
    });
    renderUi(
      <RulesPage t={en} locale="de" personality="default" languages={["de"]} rulesView="policies" />,
    );

    expect(await screen.findByText("67 Sprachpakete")).toBeInTheDocument();
    expect(screen.getByText("0 Regeln")).toBeInTheDocument();
    expect(screen.queryByText("67 packs")).not.toBeInTheDocument();
    expect(screen.queryByText("0 rules")).not.toBeInTheDocument();
  });

  it("builds a multi-language no-code pattern visually and simulates an unsaved draft", async () => {
    const engine = fakeEngine({
      routes: {
        "POST /api/lang/explain": {
          body: {
            language: "fr",
            decision: "execute",
            confidence: 1,
            speech: "Allumé.",
            stages: ["custom_pattern"],
            evidence: ["area=living_room", "domain=light"],
            matched_custom: "{verb:on} {domain} {area} {color} cinema|movie",
            policy_trace: { match: { id: "custom_pattern", score: 1, origin: "house" }, band: "execute" },
          },
        },
      },
    });
    const { user } = renderUi(
      <CustomPage t={en} locale="en" languages={["en"]} embedded />,
    );

    expect(await screen.findByText(/visual no-code pattern builder/i)).toBeInTheDocument();

    // Load a preset
    await user.click(screen.getByRole("button", { name: /universal device on/i }));

    // Append color block from palette
    await user.click(screen.getByRole("button", { name: /^color$/i }));

    // Add literal synonym word
    const wordInput = screen.getByLabelText(/word or synonyms/i);
    await user.type(wordInput, "cinema|movie");
    await user.click(screen.getByRole("button", { name: /add word/i }));

    // Pick French simulator language and run live dry-run against the unsaved draft
    await user.click(screen.getByRole("button", { name: "FR" }));
    const simInput = screen.getByPlaceholderText(/test sentence/i);
    await user.type(simInput, "allume la lumiere dans le salon");
    await user.click(screen.getByRole("button", { name: en.explainRule }));

    await waitFor(() => expect(engine.to("POST /api/lang/explain").length).toBeGreaterThanOrEqual(1));
    const explainCall = engine.to("POST /api/lang/explain").at(-1);
    const body = explainCall?.body as { language?: string; custom?: Array<{ phrase: string }> };
    expect(body.language).toBe("fr");
    expect(body.custom?.some((row) => row.phrase.includes("{verb:on}") && row.phrase.includes("{color}"))).toBe(true);
  });
});
