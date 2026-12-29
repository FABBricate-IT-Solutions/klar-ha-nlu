import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { LlmSettingsCard } from "../src/components/LlmSettingsCard";
import { en } from "../src/i18n/en";
import { fakeEngine } from "./support/fakeEngine";
import { renderUi } from "./support/render";

describe("Milestone 3: NLU-First & Fast No-Thinking Voice-LLM Studio", () => {
  it("shows the 2-tier NLU-First architecture, applies a fast preset with Thinking OFF, and probes latency on click", async () => {
    const engine = fakeEngine();
    const { user } = renderUi(<LlmSettingsCard t={en} locale="en" />);

    expect(await screen.findByText(/Tier 1 · Rust NLU Engine/i)).toBeInTheDocument();
    expect(screen.getByText(/No-Thinking Guard active/i)).toBeInTheDocument();

    // No automatic probe request on mount (preserves A-01 zero-side-effect invariant)
    expect(engine.to("POST /api/v2/llm/probe")).toHaveLength(0);

    // Click a fast local preset -> sets model & keeps Thinking OFF
    const presetBtn = await screen.findByRole("button", { name: /Gemma 3 4B/i });
    await user.click(presetBtn);
    await waitFor(() => expect(screen.getByLabelText(en.llmModel)).toHaveValue("gemma3:4b"));

    // Run live Voice-LLM probe explicitly
    await user.click(screen.getByRole("button", { name: /Test Voice-LLM/i }));
    expect(await screen.findByText(/Voice-Ready \(Instant\)/i)).toBeInTheDocument();
    expect(screen.getByText("180 ms")).toBeInTheDocument();
    expect(engine.to("POST /api/v2/llm/probe")).toHaveLength(1);
    expect(engine.to("POST /api/v2/llm/probe")[0].body).toMatchObject({
      model: "gemma3:4b",
      enable_thinking: false,
    });
  });

  it("diagnoses the Gemma/Qwen reasoning_content trap and lets the operator switch back to No-Thinking in 1 click", async () => {
    const engine = fakeEngine({
      stored: {
        llm: {
          configured: true,
          base_url: "http://localhost:11434/v1",
          model: "qwen3:4b",
          enable_thinking: true,
          provider: "ollama",
        },
      },
    });
    engine.on("POST /api/v2/llm/probe", {
      body: {
        ok: false,
        latency_ms: 2150,
        voice_grade: "error",
        model: "qwen3:4b",
        provider: "ollama",
        enable_thinking: true,
        leaked_think_tag: false,
        empty_reasoning_trap: true,
        reply_preview: "",
        error: "llm filled reasoning_content with empty content",
      },
    });

    const { user } = renderUi(<LlmSettingsCard t={en} locale="en" />);
    expect(await screen.findByText(/Thinking enabled \(higher voice latency\)/i)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Test Voice-LLM/i }));
    expect(await screen.findByText(/Reasoning-content trap detected/i)).toBeInTheDocument();

    // 1-click switch back to Fast No-Thinking Default
    await user.click(screen.getByRole("button", { name: /Use Fast No-Thinking Default/i }));
    expect(await screen.findByText(/No-Thinking Guard active/i)).toBeInTheDocument();
  });
});
