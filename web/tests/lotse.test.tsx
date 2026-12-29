import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { api } from "../src/api";
import { askLotse } from "../src/components/lotse/lotseAsk";
import { LotseConsentCard } from "../src/components/lotse/LotseConsentCard";
import { starterPrompts } from "../src/components/lotse/lotseCopy";
import { clearLotsePageSnapshot, mergeLotsePageContext, publishLotsePageSnapshot } from "../src/components/lotse/lotsePageSnapshot";
import { LotseDrawer } from "../src/components/lotse/LotseDrawer";
import { LotseMarkdown } from "../src/components/lotse/LotseMarkdown";
import { applyLotseEvent, chatHistory, finishAssistantText, parseConsentReply, type LotseLine } from "../src/components/lotse/lotseProtocol";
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

  it("deduplicates identical assistant replies in the same turn and only dispatches klar-lotse-applied on success", () => {
    const applied: string[] = [];
    const onApplied = (ev: Event) => {
      const tool = (ev as CustomEvent<{ tool?: string }>).detail?.tool;
      if (tool) applied.push(tool);
    };
    window.addEventListener("klar-lotse-applied", onApplied);
    try {
      let lines: LotseLine[] = [{ id: "u1", role: "user", content: "Glotze hinzufügen" }];
      const handlers = {
        setLines: (fn: (prev: LotseLine[]) => LotseLine[]) => {
          lines = fn(lines);
        },
        setConsent: vi.fn(),
        setSession: vi.fn(),
        setResult: vi.fn(),
        setServerChoices: vi.fn(),
        onError: vi.fn(),
        onStatus: vi.fn(),
        okLabel: "ok",
        failLabel: "fail",
        live: () => true,
      };

      // Denied write must NOT dispatch klar-lotse-applied
      applyLotseEvent({ type: "tool_call", id: "c1", name: "apply_lexicon", arguments: "{}" }, handlers);
      applyLotseEvent({ type: "tool", tool: "apply_lexicon", text: JSON.stringify({ error: "denied" }) }, handlers);
      expect(applied).toEqual([]);

      // Successful write DOES dispatch klar-lotse-applied
      applyLotseEvent({ type: "tool_call", id: "c2", name: "apply_phrases", arguments: "{}" }, handlers);
      applyLotseEvent({ type: "tool", tool: "apply_phrases", text: JSON.stringify({ ok: true }) }, handlers);
      expect(applied).toEqual(["apply_phrases"]);

      // Identical done text after an assistant bubble in the same turn is not duplicated
      const withBubbles: LotseLine[] = [
        { id: "u1", role: "user", content: "Test" },
        { id: "a1", role: "assistant", content: "Erledigt." },
        { id: "t1", role: "tool", name: "apply_phrases", args: "{}", status: "done" },
        { id: "a2", role: "assistant", content: "Erledigt." },
      ];
      const deduped = finishAssistantText(withBubbles, "Erledigt.");
      expect(deduped.filter((l) => l.role === "assistant")).toHaveLength(1);
    } finally {
      window.removeEventListener("klar-lotse-applied", onApplied);
    }
  });

  it("askLotse sends a prompt exactly once without sessionStorage double-trigger", async () => {
    window.sessionStorage.clear();
    const llmSpy = vi.spyOn(api, "llmEndpoint").mockResolvedValue({
      configured: true,
      provider: "openai",
      model: "gemma-4-E2B",
      base_url: "http://127.0.0.1:8000/v1",
    });
    const chatSpy = vi.spyOn(api, "trainerChat").mockImplementation(async (_req, onEvent) => {
      onEvent({ type: "delta", text: "Klar!" });
      onEvent({ type: "done", text: "Klar!" });
    });

    try {
      renderUi(<LotseDrawer t={de} language="de" onStatus={vi.fn()} />);
      await waitFor(() => expect(llmSpy).toHaveBeenCalled());

      askLotse("Teste meinen Satz");

      await waitFor(() => expect(screen.getByText("Klar!")).toBeInTheDocument());
      // Let any follow-up effects settle — trainerChat must still have been called only ONCE
      await new Promise((r) => setTimeout(r, 40));
      expect(chatSpy).toHaveBeenCalledTimes(1);
    } finally {
      llmSpy.mockRestore();
      chatSpy.mockRestore();
      window.sessionStorage.clear();
    }
  });

  it("offers No-Code and house-policy starter prompts on Rules views", () => {
    const onPolicies = starterPrompts(de, "de", { tab: "rules", subview: "policies" });
    expect(onPolicies.some((p) => p.includes("Hausregel"))).toBe(true);
    expect(onPolicies.some((p) => p.includes("No-Code"))).toBe(true);

    const onSentences = starterPrompts(de, "de", { tab: "rules", subview: "sentences" });
    expect(onSentences[0]).toContain("No-Code");
  });

  it("merges active page search and visible entities into TrainerPageContext only for the matching view", () => {
    publishLotsePageSnapshot({
      tab: "house",
      subview: "entities",
      search: "ess",
      domain: "light",
      visible_entities: ["light.esszimmer"],
      visible_total: 1,
    });
    const merged = mergeLotsePageContext({ tab: "house", subview: "entities" });
    expect(merged).toMatchObject({
      tab: "house",
      subview: "entities",
      search: "ess",
      domain: "light",
      visible_entities: ["light.esszimmer"],
      visible_total: 1,
    });
    const otherTab = mergeLotsePageContext({ tab: "rules", subview: "policies" });
    expect(otherTab?.visible_entities).toBeUndefined();
    clearLotsePageSnapshot("house", "entities");
    expect(mergeLotsePageContext({ tab: "house", subview: "entities" })?.search).toBeUndefined();
  });

  it("renders flat get_health payload fields from the Rust backend without showing zeroes", () => {
    renderUi(
      <LotseView
        t={de}
        actions={{ locale: "de" }}
        spec={{
          kind: "health",
          payload: {
            home_source: "live",
            entities: 368,
            assist_exposed: 42,
            areas: 19,
            floors: 3,
            leftover: 0,
            wyoming_listening: true,
            llm_configured: true,
            llm_model: "gemma-4-E2B",
            journal_total: 74,
            journal_decisions: { execute: 51, confirm: 2, clarify: 4, reject: 17 },
          },
        }}
      />,
    );
    expect(screen.getByText("368 (42 Assist)")).toBeInTheDocument();
    expect(screen.getByText("19")).toBeInTheDocument();
    expect(screen.getByText("74")).toBeInTheDocument();
    expect(screen.getByText(/Home-Sync: live/)).toBeInTheDocument();
    expect(screen.getByText(/Wyoming: Aktiv/)).toBeInTheDocument();
    expect(screen.getByText(/LLM: gemma-4-E2B/)).toBeInTheDocument();
  });

  it("preserves already-streamed assistant text when done arrives empty", () => {
    const streamed: LotseLine[] = [
      { id: "u1", role: "user", content: "Welche Tools kennst du?" },
      { id: "a1", role: "assistant", content: "- `search_house`\n- `get_entity`" },
    ];
    const finished = finishAssistantText(streamed, "");
    expect(finished).toHaveLength(2);
    expect(finished[1].role === "assistant" && finished[1].content).toContain("search_house");
  });

  it("shows live state on entity view and hides Standardlicht chip for climate entities", () => {
    renderUi(
      <LotseView
        t={de}
        actions={{ locale: "de" }}
        spec={{
          kind: "entity",
          payload: {
            entity_id: "climate.wohnzimmer",
            name: "Heizung Wohnzimmer",
            domain: "climate",
            area_name: "Wohnzimmer",
            exposed: true,
            aliases: ["Heizung"],
            nlu_ignore: false,
            preferred_light: false,
            state: "heat",
            attributes: { current_temperature: 21.5, temperature: 22 },
          },
        }}
      />,
    );
    expect(screen.getByText(/heat/)).toBeInTheDocument();
    expect(screen.getByText(/21\.5 °C/)).toBeInTheDocument();
    expect(screen.getByText(/22 °C/)).toBeInTheDocument();
    expect(screen.queryByText(/Standardlicht/i)).not.toBeInTheDocument();
  });

  it("parses natural approval and denial replies across languages for pending tool consent", () => {
    expect(parseConsentReply("ja", de)).toBe("allow_once");
    expect(parseConsentReply("Mach das!", de)).toBe("allow_once");
    expect(parseConsentReply("ja, mach das", de)).toBe("allow_once");
    expect(parseConsentReply("yes please.", en)).toBe("allow_once");
    expect(parseConsentReply("immer erlauben", de)).toBe("allow");
    expect(parseConsentReply("Always", en)).toBe("allow");
    expect(parseConsentReply("nein", de)).toBe("deny");
    expect(parseConsentReply("Abbrechen!", de)).toBe("deny");
    // Multilingual coverage across Latin, Cyrillic, Arabic, Hebrew, CJK, Indic, Greek, Thai, Turkish
    for (const yes of ["Sí!", "hazlo", "Oui", "fais-le", "Tak!", "Evet", "はい。", "好", "是", "نعم!", "כן", "हाँ", "네", "Так", "Ναι", "ใช่", "doe het", "Ndiyo"]) {
      expect(parseConsentReply(yes), yes).toBe("allow_once");
    }
    for (const no of ["Hayır", "いいえ", "لا", "לא", "नहीं", "아니요", "否", "Ні", "Όχι", "Tidak", "Hapana", "Não"]) {
      expect(parseConsentReply(no), no).toBe("deny");
    }
    expect(parseConsentReply("was ist mit der küche?", de)).toBeNull();
  });

  it("resolves pending consent from typed approvals like 'mach das' and warns on ambiguous text", async () => {
    window.sessionStorage.clear();
    const llmSpy = vi.spyOn(api, "llmEndpoint").mockResolvedValue({
      configured: true,
      model: "gemma-4-E2B",
      base_url: "http://127.0.0.1:8000/v1",
    });
    const chatSpy = vi.spyOn(api, "trainerChat").mockImplementation(async (_req, onEvent) => {
      onEvent({
        type: "consent",
        call_id: "c-write-1",
        tool: "apply_area",
        summary: "light.kugel → schlafzimmer",
        validate: { ok: true, errors: [], warnings: [], dry_run: [] },
      });
      await new Promise(() => {
        /* stays open while waiting for approval */
      });
    });
    const consentSpy = vi.spyOn(api, "trainerConsent").mockResolvedValue({
      ok: true,
      yolo: false,
      allowed: [],
    });

    try {
      const { user } = renderUi(<LotseDrawer t={de} language="de" onStatus={vi.fn()} />);

      const input = await screen.findByLabelText(de.trainerComposer);
      await user.type(input, "Ordne Kugel dem Schlafzimmer zu{enter}");

      await waitFor(() => {
        expect(screen.getByRole("status")).toHaveTextContent(new RegExp(`${de.trainerPermit}: Raum zuweisen`, "i"));
      });
      expect(input).toHaveAttribute(
        "placeholder",
        "Freigabe offen — klicken oder „ja“ / „mach das“ / „nein“ tippen…",
      );

      // Ambiguous input while consent is open must NOT be silently swallowed.
      await user.type(input, "was ist mit der küche?{enter}");
      expect(await screen.findByRole("alert")).toHaveTextContent(/Freigabe für „Raum zuweisen“ offen/i);
      expect(consentSpy).not.toHaveBeenCalled();

      // Typing "mach das" resolves the pending consent as allow_once.
      await user.clear(input);
      await user.type(input, "mach das{enter}");
      await waitFor(() => {
        expect(consentSpy).toHaveBeenCalledWith({ call_id: "c-write-1", decision: "allow_once" });
      });
    } finally {
      llmSpy.mockRestore();
      chatSpy.mockRestore();
      consentSpy.mockRestore();
    }
  });
});
