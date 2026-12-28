import { vi } from "vitest";
import type { LangOverlay } from "../../src/api";
import type { Dashboard, LlmPublic, PolicyBundle, Settings, UiState } from "../../src/types";
import {
  emptyBundle,
  languagePacks,
  matchCatalog,
  parseResult,
  storedDashboard,
  storedLlm,
  storedOverlay,
  storedPolicies,
  storedSettings,
  storedUi,
} from "./fixtures";

/** One request the UI sent. `path` is the pathname for same-origin calls and origin plus pathname otherwise. */
export type Call = {
  method: string;
  path: string;
  query: string;
  headers: Record<string, string>;
  body: unknown;
  external: boolean;
};

export type Reply = { status?: number; body?: unknown };
/** A function may return a promise, for example one that never settles, to keep a request pending.
 *  A raw `Response` is returned as-is (SSE / streaming routes). */
export type Handler = Reply | Response | ((call: Call) => Reply | Response | Promise<Reply | Response>);

/** What the engine holds. A POST that the engine accepts changes it; tests read it to see what was clobbered. */
export type Stored = {
  settings: Settings;
  ui: UiState;
  policies: PolicyBundle;
  overlay: LangOverlay;
  llm: LlmPublic;
  /** The LLM key lives in the engine only; the public endpoint view never returns it. */
  llmKey: string;
  dashboard: Dashboard;
};

export type FakeEngine = {
  stored: Stored;
  /** Every request in order, including ones no route answered. */
  calls: Call[];
  /** Same-origin requests the engine had no route for. */
  unhandled: Call[];
  /** Requests that left the engine origin, as `METHOD url`. */
  external: () => string[];
  /** Same-origin requests that write (anything but GET), as `METHOD /path`, optionally for one path. */
  writes: (path?: string) => string[];
  /** Requests for one `METHOD /path` route. */
  to: (route: string) => Call[];
  on: (route: string, handler: Handler) => void;
  /** The next `count` requests to the route answer with `status` (optional JSON body). */
  failNext: (route: string, status?: number, count?: number, body?: unknown) => void;
  /**
   * Resolves once the UI has stopped talking: no request for `quietMs`. Use it after a click whose
   * correct outcome is "nothing is sent", where there is no element to wait for.
   */
  idle: (quietMs?: number) => Promise<void>;
};

export type FakeEngineOptions = {
  stored?: Partial<Stored>;
  routes?: Record<string, Handler>;
  /** Answer 401 to every request without this `x-klar-token`, as the engine does for LAN peers. */
  requireToken?: string;
};

const STATUS_TEXT: Record<number, string> = {
  401: "Unauthorized",
  404: "Not Found",
  422: "Unprocessable Entity",
  500: "Internal Server Error",
  502: "Bad Gateway",
  503: "Service Unavailable",
};

function clone<T>(value: T): T {
  return structuredClone(value);
}

function routesFor(stored: Stored): Record<string, Handler> {
  return {
    "GET /api/settings": () => ({ body: stored.settings }),
    "POST /api/settings": (call) => {
      stored.settings = call.body as Settings;
      return { body: stored.settings };
    },
    "GET /api/ui": () => ({ body: stored.ui }),
    "POST /api/ui": (call) => {
      stored.ui = call.body as UiState;
      return { body: stored.ui };
    },
    "GET /api/dashboard": () => ({ body: stored.dashboard }),
    "GET /api/v2/conversations": { body: [] },
    "GET /api/v2/conversations/live": () =>
      new Response(new ReadableStream({ start(controller) { controller.close(); } }), {
        headers: { "content-type": "text/event-stream" },
      }),
    "GET /api/v2/last-turn": { body: null },
    "GET /api/v2/policies/history": { body: [] },
    "GET /api/v2/settings/history": { body: [] },
    "GET /api/v2/languages": { body: languagePacks },
    "GET /api/v2/intents": { body: ["HassTurnOn", "HassTurnOff", "HassGetState"] },
    "GET /api/v2/llm/endpoint": () => ({ body: stored.llm }),
    "POST /api/v2/llm/endpoint": (call) => {
      const { api_key: key, ...rest } = call.body as LlmPublic & { api_key?: string };
      if (rest.configured === false) {
        stored.llm = { configured: false, enable_thinking: false };
        stored.llmKey = "";
      } else {
        stored.llm = { ...stored.llm, ...rest };
        if (key) stored.llmKey = key;
      }
      return { body: stored.llm };
    },
    "POST /api/v2/llm/models": { body: { models: ["house-model", "other-model"] } },
    "POST /api/v2/llm/probe": (call) => {
      const body = (call.body ?? {}) as { model?: string; provider?: string; enable_thinking?: boolean };
      return {
        body: {
          ok: true,
          latency_ms: 180,
          voice_grade: "instant",
          model: body.model || stored.llm.model || "house-model",
          provider: body.provider || stored.llm.provider || "custom",
          enable_thinking: Boolean(body.enable_thinking),
          leaked_think_tag: false,
          empty_reasoning_trap: false,
          reply_preview: "OK",
        },
      };
    },
    "POST /api/v2/llm/refine": { body: { type: "done", text: "Refined.", accepted: true } },
    "POST /api/v2/llm/assist": { body: { type: "done", text: "Chat answer." } },
    "POST /api/v2/onboarding/interview": (call) => {
      const body = (call.body ?? {}) as { step?: number; locale?: string; message?: string };
      const step = Math.min(5, Math.max(0, Number(body.step ?? 0)));
      const msg = String(body.message ?? "").trim().toLowerCase();
      const patch: Record<string, unknown> = {};
      if (msg.includes("deutsch") || msg.includes("german")) patch.locale = "de";
      else if (msg.includes("english") || msg.includes("englisch")) patch.locale = "en";
      if (msg.includes("hell") || msg.includes("light")) patch.theme = "light";
      else if (msg.includes("dunkel") || msg.includes("dark")) patch.theme = "dark";
      if (msg.includes("jarvis")) patch.personality = "jarvis";
      if (msg.includes("nlu only") || msg.includes("nlu-only") || msg.includes("nur nlu") || msg.includes("kein llm")) {
        patch.llm_preset = "nlu_only";
      } else if (msg.includes("ollama")) {
        patch.llm_preset = "ollama";
      }
      const locale = String(patch.locale ?? body.locale ?? "en");
      const isDe = locale.toLowerCase().startsWith("de");
      const hasPatch = Object.keys(patch).length > 0;
      const complete = msg.includes("fertig") || msg.includes("done") || msg.includes("starten");
      const nextStep = complete
        ? 5
        : patch.llm_preset === "nlu_only"
          ? 3
          : hasPatch && step < 5
            ? step + 1
            : msg === "next" || msg === "weiter"
              ? Math.min(5, step + 1)
              : step;
      const areas = stored.dashboard.counts.rooms;
      const entities = stored.dashboard.counts.all;
      const leftover = stored.dashboard.counts.leftover;
      const choices =
        nextStep === 0
          ? [
              { id: "en-dark", label: "English · Dark", message: "English and dark" },
              { id: "de-light", label: "Deutsch · Hell", message: "Deutsch und hell" },
            ]
          : nextStep === 2
            ? [
                { id: "nlu-only", label: "NLU-Only (0 ms, offline)", message: "NLU only, no LLM" },
                { id: "ollama", label: "Local Ollama (Gemma 3 4B)", message: "Setup Ollama" },
              ]
            : [{ id: "next", label: isDe ? "Weiter →" : "Continue →", message: isDe ? "weiter" : "next" }];
      const reply = !msg
        ? isDe
          ? `Hi, ich bin Lotse! Ich sehe ${entities} Geräte in ${areas} Räumen (${leftover} offen).`
          : `Hi, I’m Lotse! I see ${entities} devices across ${areas} rooms (${leftover} open).`
        : hasPatch
          ? isDe
            ? "Übernommen! Weiter zum nächsten Schritt."
            : "Applied! Moving to the next step."
          : isDe
            ? "Nutze einen Button oder stelle eine Frage zum Setup."
            : "Pick a quick reply or ask a setup question.";
      return {
        body: {
          engine: stored.llm.configured ? "dual_ready" : "rust_deterministic",
          llm_configured: Boolean(stored.llm.configured),
          home_summary: { areas, entities, leftover },
          reply,
          next_step: nextStep,
          complete,
          choices,
          patch,
        },
      };
    },
    "GET /api/v2/policies": () => ({ body: stored.policies }),
    "POST /api/v2/policies": (call) => {
      stored.policies = call.body as PolicyBundle;
      return { body: stored.policies };
    },
    "GET /api/v2/policies/catalog": { body: matchCatalog },
    "GET /api/lang/overlay": () => ({ body: stored.overlay }),
    // A body without `custom` leaves the phrase list alone (package 1.9, engine half).
    "POST /api/lang/overlay": (call) => {
      const body = call.body as Partial<LangOverlay>;
      stored.overlay = {
        custom: body.custom ?? stored.overlay.custom,
        language: body.language ?? stored.overlay.language,
        history: stored.overlay.history,
      };
      return { body: stored.overlay };
    },
    "POST /api/v2/parse": (call) => ({ body: parseResult({ text: String((call.body as { text?: string }).text ?? "") }) }),
    "GET /api/bundle/entries": { body: emptyBundle },
    "GET /api/entities": { body: [] },
    "GET /api/gaps": { body: { leftover: [], rooms: [] } },
    "GET /api/custom": { body: [] },
    "GET /api/v2/wrong-cases/update-dialog": {
      body: { engine_version: "test", is_update: false, total: 0, changed: 0, cases: [] },
    },
    "POST /api/v2/wrong-cases/update-dialog": {
      body: { engine_version: "test", is_update: false, total: 0, changed: 0, cases: [] },
    },
    "GET /api/v2/wrong-cases/dry-run": { body: { total: 0, passed: 0, failed: 0, cases: [] } },
  };
}

function headerMap(init?: RequestInit): Record<string, string> {
  const out: Record<string, string> = {};
  new Headers(init?.headers).forEach((value, name) => {
    out[name.toLowerCase()] = value;
  });
  return out;
}

function parseBody(raw: BodyInit | null | undefined): unknown {
  if (typeof raw !== "string" || !raw) return raw ?? undefined;
  try {
    return JSON.parse(raw) as unknown;
  } catch {
    return raw;
  }
}

function respond(reply: Reply): Response {
  const status = reply.status ?? 200;
  // Through JSON like the wire: the UI never holds a reference into the engine's state.
  const text = status >= 400 && reply.body === undefined ? null : JSON.stringify(reply.body ?? null);
  return new Response(text, {
    status,
    statusText: STATUS_TEXT[status] ?? "",
    headers: { "content-type": "application/json" },
  });
}

/**
 * Replaces `fetch` with an in-memory Klar engine that remembers what was posted to it. Routes are
 * keyed `METHOD /path`. A request to any other origin is recorded as external and answered with
 * 200 `{}`, so a leak shows up as a call instead of a network error.
 */
export function fakeEngine(options: FakeEngineOptions = {}): FakeEngine {
  const stored: Stored = {
    settings: clone(storedSettings),
    ui: clone(storedUi),
    policies: clone(storedPolicies),
    overlay: clone(storedOverlay),
    llm: clone(storedLlm),
    llmKey: "sk-stored-key",
    dashboard: clone(storedDashboard),
    ...clone(options.stored ?? {}),
  };
  const routes: Record<string, Handler> = { ...routesFor(stored), ...(options.routes ?? {}) };
  const failures = new Map<string, { status: number; left: number; body?: unknown }>();
  const calls: Call[] = [];
  const unhandled: Call[] = [];
  let lastRequest = Date.now();

  const handle = async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const url = new URL(typeof input === "string" || input instanceof URL ? String(input) : input.url, window.location.href);
    const external = url.origin !== window.location.origin;
    const call: Call = {
      method: (init?.method || "GET").toUpperCase(),
      path: external ? `${url.origin}${url.pathname}` : url.pathname,
      query: url.search,
      headers: headerMap(init),
      body: parseBody(init?.body),
      external,
    };
    calls.push(call);
    lastRequest = Date.now();
    if (external) return respond({ body: {} });
    if (options.requireToken && call.headers["x-klar-token"] !== options.requireToken) {
      return respond({ status: 401 });
    }
    const route = `${call.method} ${call.path}`;
    const failure = failures.get(route);
    if (failure && failure.left > 0) {
      failure.left -= 1;
      return respond({ status: failure.status, body: failure.body });
    }
    const handler = routes[route];
    if (!handler) {
      unhandled.push(call);
      return respond({ status: 404 });
    }
    const result = typeof handler === "function" ? await handler(call) : handler;
    if (result instanceof Response) return result;
    return respond(result);
  };

  vi.stubGlobal("fetch", vi.fn(handle));

  const label = (call: Call) => `${call.method} ${call.path}`;
  return {
    stored,
    calls,
    unhandled,
    external: () => calls.filter((call) => call.external).map(label),
    writes: (path) =>
      calls.filter((call) => call.method !== "GET" && !call.external && (!path || call.path === path)).map(label),
    to: (route) => calls.filter((call) => label(call) === route),
    on: (route, handler) => {
      routes[route] = handler;
    },
    failNext: (route, status = 502, count = 1, body) => {
      failures.set(route, { status, left: count, body });
    },
    idle: async (quietMs = 150) => {
      lastRequest = Date.now();
      while (Date.now() - lastRequest < quietMs) {
        await new Promise((resolve) => setTimeout(resolve, 10));
      }
    },
  };
}
