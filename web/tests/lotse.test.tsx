import { screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { LotseConsentCard } from "../src/components/lotse/LotseConsentCard";
import { LotseMarkdown } from "../src/components/lotse/LotseMarkdown";
import { applyLotseEvent, chatHistory, type LotseLine } from "../src/components/lotse/lotseProtocol";
import { LotseToolCard } from "../src/components/lotse/LotseToolCard";
import { LotseView } from "../src/components/lotse/LotseView";
import { de } from "../src/i18n/de";
import { en } from "../src/i18n/en";
import { renderUi } from "./support/render";

describe("Lotse frontend components", () => {
  it("renders the new health diagnostics view with KPIs and journal counts", () => {
    renderUi(
      <LotseView
        t={de}
        actions={{ locale: "de" }}
        spec={{
          kind: "health",
          payload: {
            house: { entities: 42, areas: 7, floors: 2, leftover: 3 },
            sync: { connected: true, last_sync_age_s: 12 },
            wyoming: { active: true },
            llm: { configured: true, model: "gemma-4" },
            overlay_version: 5,
            journal: { total: 10, execute: 7, confirm: 1, clarify: 1, reject: 1 },
          },
        }}
      />,
    );

    expect(screen.getByText("System-Diagnose")).toBeInTheDocument();
    expect(screen.getByText("42")).toBeInTheDocument();
    expect(screen.getByText("Home-Sync: Aktiv")).toBeInTheDocument();
    expect(screen.getByText("execute · 7")).toBeInTheDocument();
  });

  it("shows localized tool card titles, error banners, and toggles collapse", async () => {
    const { user } = renderUi(
      <LotseToolCard
        name="list_gaps"
        args='{"reason":"missing_area"}'
        result={JSON.stringify({ view: "gaps", total: 2, missing_area_count: 2, weak_name_count: 0, gaps: [{ entity_id: "light.kugel", name: "Kugel", reason: "missing_area", suggested_name: "Schlafzimmer" }] })}
        status="done"
        t={de}
        actions={{ locale: "de" }}
      />,
    );

    const toggle = screen.getByRole("button", { name: /Offene Lücken prüfen/i });
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Kugel")).toBeInTheDocument();

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Kugel")).not.toBeInTheDocument();
  });

  it("renders inline YOLO confirmation in LotseConsentCard without window.confirm", async () => {
    const onDecide = vi.fn();
    const { user } = renderUi(
      <LotseConsentCard
        t={en}
        locale="en"
        onDecide={onDecide}
        consent={{
          call_id: "c1",
          tool: "apply_area",
          summary: "light.kugel → schlafzimmer",
          validate: {
            ok: true,
            errors: [],
            warnings: [],
            dry_run: [{ text: "turn on kugel", decision: "execute", compiled_risky: false }],
          },
        }}
      />,
    );

    expect(screen.getByText("light.kugel → schlafzimmer")).toBeInTheDocument();
    expect(screen.getByText("turn on kugel")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: en.trainerYolo }));
    expect(onDecide).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Enable YOLO (30m)" }));
    expect(onDecide).toHaveBeenCalledWith("yolo");
  });

  it("handles structured choices, session allowed tools, and 16-turn history in lotseProtocol", () => {
    let lines: LotseLine[] = [];
    let choices: string[] = [];
    let session = { yolo: false, allowed: [] as string[] };
    const handlers = {
      setLines: (fn: (prev: LotseLine[]) => LotseLine[]) => {
        lines = fn(lines);
      },
      setConsent: vi.fn(),
      setSession: (yolo: boolean, allowed: string[]) => {
        session = { yolo, allowed };
      },
      setResult: vi.fn(),
      setServerChoices: (next: string[]) => {
        choices = next;
      },
      onError: vi.fn(),
      onStatus: vi.fn(),
      okLabel: "ok",
      failLabel: "fail",
      live: () => true,
    };

    applyLotseEvent({ type: "delta", text: "Hallo" }, handlers);
    applyLotseEvent({ type: "choices", choices: ["Ja, prüfen", "Später"] }, handlers);
    applyLotseEvent({ type: "session", yolo: false, allowed: ["apply_area"] }, handlers);
    applyLotseEvent({ type: "done", text: "Hallo!" }, handlers);

    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatchObject({ role: "assistant", content: "Hallo!" });
    expect(choices).toEqual(["Ja, prüfen", "Später"]);
    expect(session).toEqual({ yolo: false, allowed: ["apply_area"] });

    const many: LotseLine[] = Array.from({ length: 24 }, (_, idx) => ({
      id: `l-${idx}`,
      role: idx % 2 === 0 ? "user" : "assistant",
      content: `msg ${idx}`,
    }));
    expect(chatHistory(many)).toHaveLength(16);
  });

  it("renders ordered lists, quotes, and fenced code blocks in LotseMarkdown", () => {
    renderUi(
      <LotseMarkdown
        locale="en"
        text={"# Title\n\n1. First step\n2. Second step\n\n> Tip\n\n```json\n{\"ok\":true}\n```"}
      />,
    );

    expect(screen.getByText("Title")).toBeInTheDocument();
    expect(screen.getByText("First step")).toBeInTheDocument();
    expect(screen.getByText("Tip")).toBeInTheDocument();
    expect(screen.getByText('{"ok":true}')).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy" })).toBeInTheDocument();
  });
});
