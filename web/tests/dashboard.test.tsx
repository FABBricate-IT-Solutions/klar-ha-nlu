import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { de } from "../src/i18n/de";
import { en } from "../src/i18n/en";
import { DashboardPage } from "../src/pages/Dashboard";
import type { Dashboard, Locale } from "../src/types";
import { fakeEngine } from "./support/fakeEngine";
import { storedDashboard } from "./support/fixtures";
import { renderUi } from "./support/render";

function home(data: Dashboard, locale: Locale = "en") {
  const t = locale === "de" ? de : en;
  return (
    <DashboardPage
      data={data}
      t={t}
      locale={locale}
      dismissed={[]}
      onReplay={() => undefined}
      onApply={() => undefined}
      onOpenCalibrate={() => undefined}
      canApply={false}
      onTeach={() => undefined}
      lastTurn={undefined}
      parseLanguage={locale}
    />
  );
}

describe("the LLM card on Home", () => {
  it("says that the LLM was not called yet", async () => {
    fakeEngine();
    renderUi(home(storedDashboard));

    expect(await screen.findByText(en.llmCalls)).toBeInTheDocument();
    expect(screen.getByText(en.llmNoCalls)).toBeInTheDocument();
  });

  it("shows errors, acceptance rate and token use once the LLM was called", async () => {
    fakeEngine();
    renderUi(home({
      ...storedDashboard,
      llm: {
        calls: 4,
        errors: 1,
        accepted: 3,
        rejected: 1,
        by_kind: { refine: 4 },
        by_day: [{ day: "d1", refine: 4, assist: 0, chat: 0 }],
        p50_ms: 310,
        p90_ms: 900,
        tokens: { prompt: 1200, completion: 300, total: 1500, calls_with_usage: 4 },
      },
    }));

    expect(await screen.findByText(`${en.llmErrors}: 1`)).toBeInTheDocument();
    expect(screen.getByText(`${en.llmAcceptRate}: 75${en.unitsPercent}`)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: en.llmTokens })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: en.llmLatency })).toBeInTheDocument();
    expect(screen.queryByText(en.llmNoCalls)).not.toBeInTheDocument();
  });
});

describe("mobile chart layout on Home", () => {
  it("sizes the confidence donut with an explicit fixed height and localized ready label", async () => {
    fakeEngine();
    renderUi(
      home(
        {
          ...storedDashboard,
          counts: { ...storedDashboard.counts, high: 88, medium: 8, low: 4 },
        },
        "de",
      ),
    );

    const chart = await screen.findByLabelText("confidence");
    expect(chart).toHaveClass("aspect-auto", "h-[220px]", "w-full");
    expect(chart).not.toHaveClass("aspect-square");
    expect(chart.parentElement).toHaveClass("relative", "h-[220px]", "max-w-[220px]");
    expect(chart.parentElement).toHaveTextContent("88%");
    expect(chart.parentElement).toHaveTextContent(de.coverageReady);
  });

  it("grows bar chart height cleanly when eight rooms are shown", async () => {
    fakeEngine();
    const rooms = Array.from({ length: 8 }, (_, idx) => ({
      area_id: `r${idx}`,
      name: idx === 7 ? "Hauswirtschaftsraum" : `Raum ${idx + 1}`,
      count: 4,
      high: 2,
      medium: 1,
      low: 1,
      inbox: 8 - idx,
    }));
    renderUi(home({ ...storedDashboard, rooms }, "de"));

    const heading = await screen.findByText(de.rooms);
    const card = heading.closest('[data-slot="card"]');
    const chart = card?.querySelector('[data-slot="chart"]');
    expect(chart).toHaveStyle({ height: "256px" });
  });

  it("excludes dismissed assignments from open counts on Dashboard and omits attention banner when all are dismissed", async () => {
    fakeEngine();
    renderUi(
      <DashboardPage
        data={{
          ...storedDashboard,
          counts: { ...storedDashboard.counts, leftover: 1 },
          assignment: [
            {
              entity_id: "light.hall",
              name: "Hall",
              domain: "light",
              area: null,
              suggested_area: null,
              confidence: "low",
              reasons: ["missing_area"],
              aliases: [],
              tags: [],
            },
          ],
        }}
        t={de}
        locale="de"
        dismissed={["light.hall"]}
        onReplay={() => undefined}
        onApply={() => undefined}
        onOpenCalibrate={() => undefined}
        canApply={false}
        onTeach={() => undefined}
        lastTurn={undefined}
        parseLanguage="de"
      />,
    );

    await screen.findByRole("heading", { name: de.understandsHome });
    expect(screen.queryByText(`1 ${de.needsWork}`)).not.toBeInTheDocument();
    expect(screen.queryByText(`1 ${de.open}`)).not.toBeInTheDocument();
  });
});
