import { describe, expect, it } from "vitest";
import { buildLatencyTimeline } from "../src/components/telemetry/TurnLatencyWaterfall";
import type { SessionRecord } from "../src/components/voice/voiceApi";
import type { ConversationTurn } from "../src/types";

function makeSession(
  overrides: Omit<Partial<SessionRecord>, "summary"> & { summary?: Partial<SessionRecord["summary"]> } = {},
): SessionRecord {
  const { summary: sumOver, ...rest } = overrides;
  return {
    id: "sess1",
    created_at: 1700000000,
    satellite_id: "assist_satellite.sat1",
    satellite_name: "Wohnzimmer Satellite",
    language: "de",
    transcript: "Wie ist das Wetter?",
    stt_ms: 28,
    has_clean_audio: true,
    raw_peaks: [],
    clean_peaks: [],
    assigned_person_id: null,
    ...rest,
    summary: {
      audio_s: 1.5,
      speech_s: 1.12,
      trimmed_speech_s: 1.12,
      other_voice_removed_s: 0,
      rejected: false,
      checks: 0,
      model: "accurate",
      wall_ms: 1400,
      post_speech_eos_ms: 164,
      isolated_by_voxlock: false,
      isolation_ms: 0,
      vad_segments: [[0.1, 1.22]],
      kept_segments: [[0.1, 1.22]],
      removed_segments: [],
      timeline: [],
      ...sumOver,
    },
  };
}

function makeTurn(overrides: Partial<ConversationTurn> = {}): ConversationTurn {
  return {
    ts: 1700000000,
    language: "de",
    intent: "chat",
    decision: "chat",
    confidence: 1,
    parse_us: 76,
    llm_ms: 1100,
    llm_ttft_ms: 44,
    tts_ttfb_ms: 80,
    tts_synth_ms: 1140,
    tts_ms: 20560,
    ...overrides,
  } as ConversationTurn;
}

describe("buildLatencyTimeline", () => {
  it("computes earlier firstAudioMs (~316 ms) separately from full LLM wallMs (1.30 s) on streaming turns", () => {
    const session = makeSession({ stt_ms: 28, summary: { post_speech_eos_ms: 164, stt_speculative: true } });
    const turn = makeTurn();
    const tl = buildLatencyTimeline(turn, session, "de");

    expect(tl.firstAudioMs).not.toBeNull();
    // 164 (EOS) + 28 (STT) + 0.076 (NLU) + 44 (TTFT) + 80 (TTS TTFB) = 316.076 ms
    expect(tl.firstAudioMs!).toBeCloseTo(316.076, 1);
    expect(tl.wallMs).toBeCloseTo(1292.076, 1);
    expect(tl.parallelSavedMs).toBeCloseTo(80, 1);
    expect(tl.steps.find((s) => s.id === "stt")?.label).toBe("STT (live)");
  });

  it("places speculative LocalOnnx EOS pre-STT on parallel lane 1 overlapping EOS and credits saved ms", () => {
    const session = makeSession({
      stt_ms: 12,
      summary: { post_speech_eos_ms: 160, stt_overlap_ms: 85, stt_speculative: true },
    });
    const turn = makeTurn({ llm_ms: undefined, llm_ttft_ms: undefined, tts_ttfb_ms: 70, tts_synth_ms: 70 });
    const tl = buildLatencyTimeline(turn, session, "de");

    const sttStep = tl.steps.find((s) => s.id === "stt");
    expect(sttStep).toBeDefined();
    expect(sttStep?.lane).toBe(1);
    expect(sttStep?.parallel).toBe(true);
    expect(sttStep?.startMs).toBe(75); // 160 - 85
    expect(sttStep?.ms).toBe(97); // 85 overlap + 12 post-EOS
    expect(sttStep?.label).toBe("STT (parallel)");
    expect(sttStep?.display).toBe("12 ms (85 ms im EOS)");
    expect(tl.parallelSavedMs).toBeGreaterThanOrEqual(85);
    // Wall clock: 160 (EOS) + 12 (post-EOS STT) + 0.076 (NLU) + 70 (TTS) = ~242 ms
    expect(tl.wallMs).toBeCloseTo(242.076, 1);
    expect(tl.firstAudioMs).toBeCloseTo(tl.wallMs, 1);
  });

  it("handles 0 ms post-EOS STT cleanly when LocalOnnx pre-decode completes inside EOS", () => {
    const session = makeSession({
      stt_ms: 0,
      summary: { post_speech_eos_ms: 160, stt_overlap_ms: 90, stt_speculative: true },
    });
    const tl = buildLatencyTimeline(null, session, "en");
    const sttStep = tl.steps.find((s) => s.id === "stt");
    expect(sttStep?.display).toBe("0 ms (90 ms in EOS)");
    expect(tl.wallMs).toBe(160);
    expect(tl.parallelSavedMs).toBe(90);
  });
});
