import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "../src/App";
import { LOTSE_ASK_EVENT } from "../src/components/lotse/lotseAsk";
import { en } from "../src/i18n/en";
import { DashboardPage } from "../src/pages/Dashboard";
import type { Dashboard, ResultWindow } from "../src/types";
import { fakeEngine } from "./support/fakeEngine";
import { storedDashboard } from "./support/fixtures";
import { renderUi } from "./support/render";

function richResults(): ResultWindow {
  return {
    total: 10,
    window_ms: 7 * 24 * 60 * 60 * 1000,
    decision_mix: { execute: 7, confirm: 1, clarify: 1, reject: 1, chat: 0, error: 0 },
    top_rejections: [{ reason: "no_target", count: 1 }],
    repeats_within_30s: 1,
    matcher_hit_rates: [{ id: "grounded_entities", hits: 7, attempts: 8, rate: 7 / 8 }],
    nlu_autonomy_rate: 0.8,
    latency_us: {
      samples: 10,
      p50_us: 420,
      p90_us: 1400,
      p99_us: 2900,
      max_us: 2900,
      avg_us: 640,
      buckets: [
        { label: "<0.5ms", count: 6 },
        { label: "0.5–1ms", count: 2 },
        { label: "1–3ms", count: 2 },
        { label: "3–10ms", count: 0 },
        { label: ">10ms", count: 0 },
      ],
    },
    by_domain: [
      {
        key: "light",
        total: 6,
        execute: 6,
        confirm: 0,
        clarify: 0,
        reject: 0,
        chat: 0,
        repeats: 0,
        avg_confidence: 0.96,
        avg_latency_us: 380,
        friction_rate: 0,
      },
      {
        key: "climate",
        total: 4,
        execute: 1,
        confirm: 1,
        clarify: 1,
        reject: 1,
        chat: 0,
        repeats: 1,
        avg_confidence: 0.52,
        avg_latency_us: 1200,
        friction_rate: 0.75,
      },
    ],
    by_area: [
      {
        key: "living_room",
        total: 6,
        execute: 5,
        confirm: 0,
        clarify: 1,
        reject: 0,
        chat: 0,
        repeats: 0,
        avg_confidence: 0.9,
        avg_latency_us: 410,
        friction_rate: 0.1667,
      },
    ],
    confidence_points: [
      { confidence: 0.95, margin: 0.42, decision: "execute", latency_us: 380, matcher: "grounded_entities", domain: "light" },
      { confidence: 0.35, margin: 0.04, decision: "reject", latency_us: 1200, matcher: "fallback_temperature", domain: "climate" },
    ],
    hourly_activity: Array.from({ length: 24 }, (_, hour) => ({
      hour,
      total: hour === 18 ? 6 : 0,
      execute: hour === 18 ? 5 : 0,
      friction: hour === 18 ? 1 : 0,
    })),
  };
}

function renderDashboard(data: Dashboard) {
  return renderUi(
    <DashboardPage
      data={data}
      t={en}
      locale="en"
      dismissed={[]}
      onReplay={() => undefined}
      onApply={() => undefined}
      onOpenCalibrate={() => undefined}
      canApply={false}
      onTeach={() => undefined}
      lastTurn={undefined}
      parseLanguage="en"
    />,
  );
}

describe("next-gen telemetry dashboard & command palette", () => {
  it("renders autonomy, latency KPIs and switches correlation lenses", async () => {
    fakeEngine();
    const { user } = renderDashboard({ ...storedDashboard, results: richResults() });

    expect(await screen.findByText("80%")).toBeInTheDocument();
    expect(screen.getByText("420 µs")).toBeInTheDocument();
    expect(await screen.findByText("climate")).toBeInTheDocument();
    expect(screen.getByText("living_room")).toBeInTheDocument();

    const askSpy = vi.fn();
    window.addEventListener(LOTSE_ASK_EVENT, askSpy);
    await user.click(screen.getByRole("button", { name: /climate/i }));
    expect(askSpy).toHaveBeenCalledTimes(1);
    window.removeEventListener(LOTSE_ASK_EVENT, askSpy);

    await user.click(screen.getByRole("tab", { name: /confidence/i }));
    expect(screen.getByText(/safe execute zone/i)).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: /24h & latency/i }));
    expect(screen.getByText(/p50 420 µs/i)).toBeInTheDocument();
  });

  it("runs an inline live NLU test right inside the hero", async () => {
    const engine = fakeEngine();
    const { user } = renderDashboard(storedDashboard);

    const input = await screen.findByLabelText(/test any command/i);
    await user.type(input, "turn on kitchen light");
    await user.click(screen.getByRole("button", { name: "Test" }));

    await waitFor(() => expect(engine.to("POST /api/v2/parse")).toHaveLength(1));
    expect(await screen.findByRole("status")).toBeInTheDocument();
  });

  it("opens the global command palette from the topbar and runs live parse preview", async () => {
    const engine = fakeEngine();
    const { user } = renderUi(<App />);
    await screen.findByRole("heading", { name: en.understandsHome });

    await user.click(screen.getByRole("button", { name: /test or jump/i }));
    const dialog = await screen.findByRole("dialog", { name: /test or jump/i });
    expect(dialog).toBeInTheDocument();

    const search = screen.getByLabelText(/test or jump/i, { selector: "input" });
    await user.type(search, "turn on light");

    await waitFor(() => expect(engine.to("POST /api/v2/parse").length).toBeGreaterThanOrEqual(1));
    expect(await screen.findByText(/live nlu preview/i)).toBeInTheDocument();

    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /test or jump/i })).not.toBeInTheDocument());
  });
});
