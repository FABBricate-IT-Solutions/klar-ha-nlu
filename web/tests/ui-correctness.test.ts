import fs from "node:fs";
import path from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { ensureWizardMessages, loadAllWizardOverlays, wizardMessages } from "../src/i18n/wizard";

/** Relative luminance for sRGB hex (#rrggbb). */
function luminance(hex: string): number {
  const raw = hex.replace("#", "");
  const channels = [0, 1, 2].map((i) => {
    const value = Number.parseInt(raw.slice(i * 2, i * 2 + 2), 16) / 255;
    return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * channels[0]! + 0.7152 * channels[1]! + 0.0722 * channels[2]!;
}

function contrast(a: string, b: string): number {
  const left = luminance(a);
  const right = luminance(b);
  const lighter = Math.max(left, right);
  const darker = Math.min(left, right);
  return (lighter + 0.05) / (darker + 0.05);
}

describe("wizard locale key sets (U-16 acceptance)", () => {
  beforeAll(async () => {
    await loadAllWizardOverlays();
  });

  it("keeps the same key set for every wizard JSON pack", () => {
    const dir = path.resolve(__dirname, "../src/i18n/wizard");
    const files = fs.readdirSync(dir).filter((name) => name.endsWith(".json"));
    expect(files.length).toBeGreaterThan(60);
    const base = new Set(Object.keys(JSON.parse(fs.readFileSync(path.join(dir, files[0]!), "utf8")) as object));
    for (const file of files) {
      const keys = new Set(Object.keys(JSON.parse(fs.readFileSync(path.join(dir, file), "utf8")) as object));
      expect([...keys].sort(), file).toEqual([...base].sort());
    }
  });

  it("merges overlays onto the oracle without dropping required titles", async () => {
    const fr = await ensureWizardMessages("fr");
    expect(fr.whatTitle.length).toBeGreaterThan(0);
    expect(fr.pathTitle.length).toBeGreaterThan(0);
  });

  it("translates the four chrome step titles out of English (U-16)", async () => {
    const en = await ensureWizardMessages("en");
    for (const code of ["fr", "nl", "ja", "ar", "de-AT"]) {
      const copy = await ensureWizardMessages(code);
      expect(copy.chromeTitle, code).not.toBe(en.chromeTitle);
      expect(copy.unitsTitle, code).not.toBe(en.unitsTitle);
      expect(copy.restTitle, code).not.toBe(en.restTitle);
      expect(copy.tutorialTitle, code).not.toBe(en.tutorialTitle);
    }
  });
});

describe("theme contrast (U-15)", () => {
  it("keeps body and brand text above 4.5:1 on both themes", () => {
    expect(contrast("#f4efe6", "#151515")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#f4efe6", "#1e1e1e")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#1a1918", "#f5f0e7")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#b7b0a4", "#151515")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#b7b0a4", "#262626")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#635d54", "#f5f0e7")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#635d54", "#ece5d8")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#df7e3e", "#151515")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#9a4018", "#f5f0e7")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#ffffff", "#b34f1f")).toBeGreaterThanOrEqual(4.5);
    expect(contrast("#ffffff", "#9a4018")).toBeGreaterThanOrEqual(4.5);
  });

  it("keeps tab rails single-row horizontally scrollable instead of wrapping onto ragged mobile rows", () => {
    const css = fs.readFileSync(path.resolve(__dirname, "../src/theme.css"), "utf8");
    const block = css.slice(css.indexOf("/* Unified Klar! tab rail"), css.indexOf(".sr-only, input.sr-only"));
    expect(block).toContain("flex-wrap: nowrap;");
    expect(block).toContain("overflow-x: auto;");
    expect(block).toContain("data-overflow-right");
    expect(block).toContain("data-overflow-left");
  });
});
