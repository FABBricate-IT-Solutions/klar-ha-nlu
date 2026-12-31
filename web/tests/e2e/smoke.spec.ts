import type { Page } from "@playwright/test";
import { en } from "../../src/i18n/en";
import { expect, test } from "./engine";

// Smoke test: the built UI, served by a real engine, in a real browser. It covers what jsdom
// cannot: the engine's own answers, the bundle as it ships, and layout.

type Settings = { nlu_rag: boolean; languages: string[] };
type UiState = { wizard_done: boolean; locale: string };
type Policies = { policies: { id: string; label: string; enabled: boolean }[] };
type Overlay = { custom: { phrase: string }[]; language: { sets: Record<string, { add?: string[] }> } };

/** Collects what a healthy page must not produce: script errors and requests to an unexpected host. */
function watch(page: Page, origin: string) {
  const errors: string[] = [];
  const foreign = new Set<string>();
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (url.protocol !== "http:" && url.protocol !== "https:") return;
    if (url.origin !== origin) foreign.add(url.origin);
  });
  return { errors, foreign };
}

test("a fresh engine greets with the setup wizard and remembers that it was finished", async ({ page, engine }) => {
  const seen = watch(page, engine.url);
  await page.goto(engine.url);

  const wizard = page.getByRole("dialog");
  await expect(wizard).toBeVisible();
  await expect(wizard.getByRole("button", { name: "1", exact: true })).toHaveAttribute("aria-current", "step");
  await wizard.getByRole("button", { name: "7", exact: true }).click();
  await wizard.getByRole("button", { name: "Done", exact: true }).click();
  await expect(wizard).toBeHidden();

  await expect.poll(async () => (await engine.api<UiState>("/api/ui")).wizard_done).toBe(true);
  await page.reload();
  await expect(page.getByRole("heading", { name: en.understandsHome })).toBeVisible();
  await expect(page.getByRole("dialog")).toBeHidden();
  expect(seen.errors).toEqual([]);
  expect([...seen.foreign]).toEqual([]);
});

test("a changed setting reaches the engine and survives a reload", async ({ page, engine }) => {
  await engine.finishSetup();
  const before = await engine.api<Settings>("/api/settings");
  expect(before.nlu_rag).toBe(false);
  await page.goto(`${engine.url}/#/settings/engine`);

  const toggle = page.getByRole("switch", { name: en.nluRag });
  await expect(toggle).toHaveAttribute("aria-checked", "false");
  await toggle.click();
  await page.getByRole("button", { name: en.save, exact: true }).click();
  await expect(page.getByText(en.saveOk)).toBeVisible();

  expect((await engine.api<Settings>("/api/settings")).nlu_rag).toBe(true);
  await page.reload();
  await expect(page.getByRole("switch", { name: en.nluRag })).toHaveAttribute("aria-checked", "true");
});

test("the Lab parses a sentence with the engine and shows what it would do", async ({ page, engine }) => {
  await engine.finishSetup();
  const seen = watch(page, engine.url);
  await page.goto(`${engine.url}/#/lab`);

  await page.getByLabel(en.command).fill("turn on the kitchen light");
  await page.getByRole("button", { name: en.analyze, exact: true }).click();

  const path = page.getByLabel(en.labThisTurn);
  await expect(path).toContainText("HassTurnOn");
  await expect(page.locator(".page.lab")).toHaveAttribute("data-band", "execute");
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(seen.errors).toEqual([]);
  expect([...seen.foreign]).toEqual([]);
});

test("a new house rule is stored by the engine and the rule lanes scroll inside themselves", async ({ page, engine }) => {
  await engine.finishSetup();
  expect((await engine.api<Policies>("/api/v2/policies")).policies).toEqual([]);
  await page.goto(`${engine.url}/#/rules/policies`);

  await page.getByRole("button", { name: en.addRule, exact: true }).click();
  await page.getByRole("button", { name: en.save, exact: true }).click();
  await expect(page.getByText(en.saveOk).first()).toBeVisible();

  const stored = await engine.api<Policies>("/api/v2/policies");
  expect(stored.policies).toHaveLength(1);
  // New rules start disabled until a when clause is filled (U-09).
  expect(stored.policies[0].enabled).toBe(false);

  // Policy panels expand to their full natural height without a nested inner scrollbar.
  const lanes = page.locator(".klar-policy-panel .lane-body");
  await expect(lanes).toHaveCount(2);
  for (const lane of await lanes.all()) {
    const style = await lane.evaluate((node) => {
      const computed = getComputedStyle(node);
      return { overflowY: computed.overflowY, maxHeight: computed.maxHeight };
    });
    expect(style.overflowY).toBe("visible");
    expect(style.maxHeight).toBe("none");
  }
});

test("a phrase added under Phrases survives a lexicon change under Policies in the same visit", async ({ page, engine }) => {
  await engine.finishSetup();
  const phrases = async () => (await engine.api<Overlay>("/api/lang/overlay")).custom.map((row) => row.phrase);
  await page.goto(`${engine.url}/#/rules/sentences`);

  await page.locator("#klar-custom-phrase").fill("film ab bitte");
  await page.getByRole("button", { name: en.addPhrase, exact: true }).first().click();
  await expect.poll(phrases).toEqual(["film ab bitte"]);

  // The Rules page read the phrase list before the phrase existed; its copy is stale now.
  await page.locator("nav.subnav").getByRole("button", { name: en.policies, exact: true }).click();
  const lane = page.locator('[data-lane="language"]');
  await lane.locator("input").nth(1).fill("glotze");
  await lane.getByRole("button", { name: en.lexiconAdd, exact: true }).click();

  await expect
    .poll(async () => (await engine.api<Overlay>("/api/lang/overlay")).language.sets["nouns.media_nouns"]?.add)
    .toEqual(["glotze"]);
  expect(await phrases()).toEqual(["film ab bitte"]);
});

test("the navigation menu opens on a phone-sized screen and leads to Settings", async ({ page, engine }) => {
  await engine.finishSetup();
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto(engine.url);

  // Header status badges ("X open" and mode) stay hidden on mobile so they never overlap the brand.
  await expect(page.locator("header.topbar .status")).toBeHidden();

  // Dashboard cards and chart SVGs must fit inside the 390px mobile viewport and stay within their cards.
  await expect(page.locator('.page [data-slot="card"]').first()).toBeVisible();
  const dashboardLayout = await page.evaluate(() => {
    const vw = window.innerWidth;
    const cardOverflow = [...document.querySelectorAll('.page [data-slot="card"]')].filter(
      (node) => node.getBoundingClientRect().right > vw + 1,
    ).length;
    const chartOverflow = [...document.querySelectorAll('.page [data-slot="chart"]')].filter((chart) => {
      const card = chart.closest('[data-slot="card"]');
      const svg = chart.querySelector("svg.recharts-surface");
      if (!card || !svg) return false;
      const cr = card.getBoundingClientRect();
      const sr = svg.getBoundingClientRect();
      return sr.left < cr.left - 1 || sr.right > cr.right + 1 || sr.top < cr.top - 1 || sr.bottom > cr.bottom + 1;
    }).length;
    const donut = document.querySelector('[aria-label="confidence"]');
    const donutOverlay = donut?.parentElement?.querySelector(".pointer-events-none");
    const donutSvg = donut?.querySelector("svg.recharts-surface");
    let donutCenterDelta = 0;
    if (donutOverlay && donutSvg) {
      const or = donutOverlay.getBoundingClientRect();
      const sr = donutSvg.getBoundingClientRect();
      donutCenterDelta = Math.max(
        Math.abs((or.top + or.bottom) / 2 - (sr.top + sr.bottom) / 2),
        Math.abs((or.left + or.right) / 2 - (sr.left + sr.right) / 2),
      );
    }
    return { cardOverflow, chartOverflow, donutCenterDelta };
  });
  expect(dashboardLayout.cardOverflow).toBe(0);
  expect(dashboardLayout.chartOverflow).toBe(0);
  expect(dashboardLayout.donutCenterDelta).toBeLessThanOrEqual(2);

  // Conversations search input stays usable (not squished beside the decision select) on mobile.
  await page.goto(`${engine.url}/#/conversations`);
  const searchWidth = await page.getByLabel(en.journalSearch).evaluate((node) => node.getBoundingClientRect().width);
  expect(searchWidth).toBeGreaterThan(200);

  await page.getByRole("button", { name: en.menu, exact: true }).click();
  await page.getByRole("navigation", { name: "Klar!" }).getByRole("link", { name: en.settings, exact: true }).click();

  await expect(page.getByRole("heading", { name: en.settings, exact: true })).toBeVisible();
  expect(new URL(page.url()).hash).toBe("#/settings/llm");

  // Klar Voice model catalog cards must not overflow horizontally on mobile viewports, and shell fills viewport.
  await page.goto(`${engine.url}/#/settings/klar_voice`);
  await expect(page.locator(".voice-studio")).toBeVisible();
  const voiceOverflow = await page.evaluate(() => {
    const vw = window.innerWidth;
    const shell = document.querySelector(".app-shell");
    const shellGap = shell ? Math.abs(shell.getBoundingClientRect().height - window.innerHeight) : 999;
    const cardOverflows = [...document.querySelectorAll('.voice-studio [data-slot="card"] *')].filter((node) => {
      const style = getComputedStyle(node);
      if (style.display === "none" || style.visibility === "hidden") return false;
      const r = node.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && r.right > vw + 2;
    }).length;
    return { shellGap, cardOverflows };
  });
  expect(voiceOverflow.shellGap).toBeLessThanOrEqual(1);
  expect(voiceOverflow.cardOverflows).toBe(0);

  // Voice People card with an enrolled person + all 7 color swatches + delete button must stay within 390px.
  await engine.api("/api/v2/voice/people", { name: "Lars" });
  await page.goto(`${engine.url}/#/voice/people`);
  await expect(page.getByText("Lars", { exact: true })).toBeVisible();
  const peopleOverflow = await page.evaluate(() => {
    const vw = window.innerWidth;
    return [...document.querySelectorAll('.voice-studio [data-slot="card"] *')].filter((node) => {
      const style = getComputedStyle(node);
      if (style.display === "none" || style.visibility === "hidden") return false;
      const r = node.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && r.right > vw + 2;
    }).length;
  });
  expect(peopleOverflow).toBe(0);

  // When embedded same-origin inside Home Assistant's <hass-subpage> iframe, Klar expands past the
  // 34px bottom safe-area dead bar and forwards --safe-area-inset-bottom into --klar-safe-bottom.
  await page.setViewportSize({ width: 393, height: 852 });
  await page.setContent(`<!doctype html>
    <html style="height:100%"><body style="margin:0;height:100%;--header-height:56px;--safe-area-inset-top:59px;--safe-area-inset-bottom:34px">
      <hass-subpage style="display:block;height:100%"></hass-subpage>
      <script>
        const sp = document.querySelector("hass-subpage");
        const sr = sp.attachShadow({ mode: "open" });
        sr.innerHTML = '<style>.toolbar{height:115px}.content{position:relative;height:calc(100% - 1px - var(--header-height) - var(--safe-area-inset-top) - var(--safe-area-inset-bottom));padding-bottom:var(--safe-area-inset-bottom);overflow:auto}</style><div class="toolbar"></div><div class="content"><slot></slot></div>';
        const f = document.createElement("iframe");
        f.style.cssText = "border:0;display:block;width:100%;height:100%";
        f.src = ${JSON.stringify(`${engine.url}/#/home`)};
        sp.appendChild(f);
      </script>
    </body></html>`);
  const frameEl = page.locator("iframe");
  await expect.poll(async () => {
    const box = await frameEl.boundingBox();
    return box ? Math.round(box.y + box.height) : 0;
  }).toBeGreaterThanOrEqual(850);
  const safeInsets = await page.frames()[1].evaluate(() => ({
    bottom: getComputedStyle(document.documentElement).getPropertyValue("--klar-safe-bottom").trim(),
    top: getComputedStyle(document.documentElement).getPropertyValue("--klar-safe-top").trim(),
  }));
  expect(safeInsets.bottom).toBe("34px");
  expect(safeInsets.top).toBe("0px");
  const headerBg = await page.evaluate(() =>
    getComputedStyle(document.querySelector("hass-subpage")!).getPropertyValue("--app-header-background-color").trim(),
  );
  expect(headerBg).toBe("#1a1a1a");
});
