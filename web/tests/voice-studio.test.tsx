import { fireEvent, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { defaultUi } from "../src/appDefaults";
import { VoiceEngine } from "../src/components/voice/VoiceEngine";
import { VoiceEnrollSheet } from "../src/components/voice/VoiceEnrollSheet";
import { VoicePeople } from "../src/components/voice/VoicePeople";
import { VoiceSatellites } from "../src/components/voice/VoiceSatellites";
import { VoiceSessions } from "../src/components/voice/VoiceSessions";
import { VoiceTtsClonePanel } from "../src/components/voice/VoiceTtsClonePanel";
import { VoiceWaveform } from "../src/components/voice/VoiceWaveform";
import { de as deMessages } from "../src/i18n/de";
import {
  formatVoiceTime,
  voiceApi,
  type PersonSummary,
  type SatelliteView,
  type SessionRecord,
  type VoiceStatus,
} from "../src/components/voice/voiceApi";
import { voiceCopy } from "../src/components/voice/voiceCopy";
import { VoicePage } from "../src/pages/VoicePage";
import { mergeTurnsAndVoiceSessions } from "../src/lib/correlateTimeline";
import { hrefFor, parseHash } from "../src/routes";
import { renderUi } from "./support/render";

const sampleStatus: VoiceStatus = {
  health: {
    enabled: true,
    onnx_compiled: true,
    wyoming_stt_addr: "0.0.0.0:10541",
    wyoming_stt_up: true,
    vad_backend: "silero_onnx",
    voxlock_loaded: true,
    available_models: ["ReDimNet2 B3"],
    enrolled_people: 2,
    satellites: 1,
    ha_connected: true,
  },
  settings: {
    speaker_model: "auto",
    recognition_threshold_accurate: 0.5,
    recognition_threshold_light: 0.48,
    other_voice_threshold_accurate: 0.29,
    other_voice_threshold_light: 0.28,
    finished_speaking: "default",
    take_short_answers: true,
    trailing_silence_s: 0.55,
    spectral_denoise: true,
    voice_isolation: true,
    max_session_s: 30,
    max_stored_sessions: 120,
    session_retention_days: 14,
    publish_ha_sensors: true,
    auto_asr_boost: true,
    ha_url: "http://ha.local:8123",
    ha_token: "",
    stt_upstream_mode: "openai_http",
    stt_upstream_url: "http://stt.local:8080/v1/audio/transcriptions",
    stt_upstream_model: "whisper-large-v3-turbo",
    stt_upstream_api_key: "",
    stt_upstream_wyoming_host: "127.0.0.1",
    stt_upstream_wyoming_port: 10300,
    stt_prompt: "",
    stt_prompt_file: "",
    default_language: "de",
  },
  ha: {
    connected: true,
    persons: [{ entity_id: "person.lars", name: "Lars", state: "home" }],
    calendars: [],
    todos: [],
    media_players: [],
    stt_entities: [{ entity_id: "stt.home_assistant_cloud", name: "Home Assistant Link", state: "unknown" }],
  },
  models: [
    {
      key: "silero_vad",
      filename: "silero_vad.onnx",
      title: "Silero VAD v5",
      role: "vad",
      approx_mb: 2,
      license: "MIT",
      downloadable: true,
      present: true,
      verified: true,
      size_bytes: 2_300_000,
    },
    {
      key: "redimnet2_b3",
      filename: "redimnet2_b3.onnx",
      title: "ReDimNet2 B3",
      role: "speaker",
      approx_mb: 48,
      license: "Apache-2.0",
      downloadable: false,
      present: true,
      verified: false,
      size_bytes: 48_000_000,
    },
  ],
  recent_speaker: {
    satellite_id: "assist_satellite.wohnzimmer",
    satellite_name: "Wohnzimmer",
    speaker: { id: "p1", name: "Lars", color: "#5b8def", score: 0.87, margin: 0.41 },
    recorded_at_unix: 1_767_000_000,
  },
  people_count: 2,
  sessions_count: 1,
  voxlock_last_rtf: 0.42,
};

const sampleSession: SessionRecord = {
  id: "s1",
  created_at: 1_767_000_000,
  satellite_id: "assist_satellite.wohnzimmer",
  satellite_name: "Wohnzimmer",
  language: "de",
  transcript: "Mach das Licht im Wohnzimmer an",
  stt_ms: 195,
  has_clean_audio: true,
  raw_peaks: [0.1, 0.4, 0.8, 0.6, 0.2],
  clean_peaks: [0.3, 0.9, 0.7],
  summary: {
    speaker: { id: "p1", name: "Lars", color: "#5b8def", score: 0.87, margin: 0.41 },
    rejected: false,
    audio_s: 3.2,
    speech_s: 2.7,
    checks: 3,
    vad_segments: [[0.2, 3.0]],
    trimmed_speech_s: 1.9,
    other_voice_removed_s: 0.8,
    isolated_by_voxlock: true,
    isolation_ms: 210,
    model: "ReDimNet2 B3",
    wall_ms: 240,
    kept_segments: [[0.2, 2.1]],
    removed_segments: [[2.2, 3.0]],
    timeline: [{ t: 0.2, kind: "identify", score: 0.87 }],
  },
};

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Klar Voice routing & Studio UI", () => {
  it("parses and generates voice deep links", () => {
    expect(parseHash("#/voice/overview")).toEqual({ tab: "home" });
    expect(parseHash("#/voice/satellites")).toEqual({ tab: "voice", voice_view: "satellites" });
    expect(parseHash("#/voice/engine")).toEqual({ tab: "settings", settings_view: "klar_voice" });
    expect(parseHash("#/voice/sessions")).toEqual({ tab: "conversations" });
    expect(parseHash("#/lab")).toEqual({ tab: "settings", settings_view: "lab" });
    expect(hrefFor("voice", { ...defaultUi, voice_view: "people" })).toBe("#/voice/people");
  });

  it("renders VoicePage people & satellites tabs with settings shortcut", async () => {
    vi.spyOn(voiceApi, "status").mockResolvedValue(sampleStatus);
    vi.spyOn(voiceApi, "people").mockResolvedValue([]);
    vi.spyOn(voiceApi, "satellites").mockResolvedValue([]);
    vi.spyOn(voiceApi, "subscribeLive").mockImplementation(() => new Promise(() => {}));

    renderUi(
      <VoicePage
        locale="en"
        voiceView="people"
        onVoiceView={() => {}}
        onOpenVoiceSettings={() => {}}
      />,
    );

    expect(await screen.findByRole("heading", { name: "Klar Voice" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /People/i })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /Satellites/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Engine & Models/i })).toBeInTheDocument();
  });

  it("renders VoiceWaveform A/B switch and VoxLock badge", async () => {
    const { user } = renderUi(<VoiceWaveform session={sampleSession} copy={voiceCopy("en")} />);

    expect(screen.getByText(/VoxLock v2/i)).toBeInTheDocument();
    const rawBtn = screen.getByRole("button", { name: /Raw/i });
    await user.click(rawBtn);
    expect(screen.getByText(/other voice cut/i)).toBeInTheDocument();
  });

  it("formats Unix second/millisecond timestamps safely without Invalid Date", () => {
    const formattedSec = formatVoiceTime(1_767_000_000);
    expect(formattedSec).not.toContain("Invalid");
    expect(formattedSec).not.toBe("—");
    const formattedMs = formatVoiceTime(undefined, 1_767_000_000_000);
    expect(formattedMs).toBe(formattedSec);
    expect(formatVoiceTime(undefined, undefined)).toBe("—");
    expect(formatVoiceTime(Number.NaN)).toBe("—");
  });

  it("renders rounded model sizes and Rust log entries with ts + target", async () => {
    const statusWithFloat: VoiceStatus = {
      ...sampleStatus,
      models: [{ ...sampleStatus.models[0], approx_mb: 2.299999952316284 }],
    };
    const { user } = renderUi(
      <VoiceEngine
        status={statusWithFloat}
        logs={[{ ts: 1_767_000_000, level: "info", target: "wyoming", message: "Wyoming STT listening" }]}
        copy={voiceCopy("en")}
        onRefresh={() => {}}
      />,
    );
    await user.click(screen.getByRole("tab", { name: /Models/i }));
    expect(screen.getByText(/~2\.3 MB/)).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: /System & Logs/i }));
    await user.click(screen.getByRole("tab", { name: /Live Logs/i }));
    expect(screen.getByText("[wyoming]")).toBeInTheDocument();
    expect(screen.queryByText(/Invalid Date/)).not.toBeInTheDocument();
  });

  it("visualizes live model download progress, speed, ETA, verifying state, and error retry", async () => {
    const downloadingStatus: VoiceStatus = {
      ...sampleStatus,
      models: [
        {
          ...sampleStatus.models[0],
          present: false,
          verified: false,
          size_bytes: 0,
          progress: {
            downloading: true,
            stage: "downloading",
            bytes_done: 10 * 1_048_576,
            bytes_total: 20 * 1_048_576,
            speed_bps: 5 * 1_048_576,
            error: null,
          },
        },
        {
          ...sampleStatus.models[1],
          present: false,
          verified: false,
          downloadable: true,
          size_bytes: 0,
          progress: {
            downloading: false,
            stage: "error",
            bytes_done: 0,
            bytes_total: 10 * 1_048_576,
            speed_bps: 0,
            error: "download HTTP 502 for redimnet2_b3.onnx",
          },
        },
      ],
    };
    const { user } = renderUi(
      <VoiceEngine status={downloadingStatus} logs={[]} locale="de" copy={voiceCopy("de")} onRefresh={() => {}} />,
    );
    await user.click(screen.getByRole("tab", { name: /Modelle/i }));

    expect(screen.getByText("10.0 MB / 20.0 MB")).toBeInTheDocument();
    expect(screen.getByText("5.0 MB/s")).toBeInTheDocument();
    expect(screen.getByText("~2 s")).toBeInTheDocument();
    expect(screen.getByText("50%")).toBeInTheDocument();
    expect(screen.getByText("download HTTP 502 for redimnet2_b3.onnx")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Nochmal/i })).toBeInTheDocument();
  });

  it("handles missing navigator.mediaDevices on HTTP LAN without crashing and defaults to HA Satellite", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    Object.defineProperty(navigator, "mediaDevices", {
      value: undefined,
      configurable: true,
    });
    const startSpy = vi.spyOn(voiceApi, "startBrowserEnroll");

    const person: PersonSummary = {
      id: "p1",
      name: "lars",
      color: "#4F8A6E",
      sample_count: 1,
      total_speech_s: 3.5,
      has_voice: true,
      samples: [],
      created_at: 1_767_000_000,
      things: { person_entity: null, calendar: null, todo_list: null, playlist: null },
    };
    const sat: SatelliteView = {
      entity_id: "assist_satellite.wohnzimmer",
      name: "Wohnzimmer Satellite",
      state: "idle",
      area: "Wohnzimmer",
      voice_match_enabled: true,
      trimming_enabled: true,
      denoise_enabled: true,
      isolation_enabled: true,
      chime_cut_ms: 0,
      policy: "anyone",
      allowed_people: [],
      eos_override: null,
      last_speaker: null,
      last_transcript: null,
      last_seen_at: null,
    };

    try {
      const { user } = renderUi(
        <VoiceEnrollSheet
          open
          person={person}
          satellites={[sat]}
          language="de"
          registerLiveListener={() => {}}
          copy={voiceCopy("de")}
          onClose={() => {}}
          onSaved={() => {}}
        />,
      );

      // Should default to HA Satellite tab when browser mic is unavailable in insecure HTTP context.
      expect(screen.getByRole("button", { name: /Über Satellit trainieren/i })).toBeInTheDocument();

      // Switching to Browser-Mikrofon shows a helpful HTTPS/localhost notice and disables recording.
      await user.click(screen.getByRole("tab", { name: /Browser-Mikrofon/i }));
      expect(screen.getByText(/HTTPS oder localhost/i)).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /Aufnahme starten/i })).toBeDisabled();
      expect(startSpy).not.toHaveBeenCalled();

      // One-click switch back to HA Satellite works cleanly.
      await user.click(screen.getByRole("button", { name: /HA-Satellit nutzen/i }));
      expect(screen.getByRole("button", { name: /Über Satellit trainieren/i })).toBeInTheDocument();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        value: originalMediaDevices,
        configurable: true,
      });
    }
  });

  it("acquires microphone before creating a backend browser enrollment session", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    const getUserMedia = vi.fn().mockRejectedValue(new Error("Permission denied"));
    Object.defineProperty(navigator, "mediaDevices", {
      value: { getUserMedia },
      configurable: true,
    });
    const startSpy = vi.spyOn(voiceApi, "startBrowserEnroll");

    const person: PersonSummary = {
      id: "p1",
      name: "lars",
      color: "#4F8A6E",
      sample_count: 0,
      total_speech_s: 0,
      has_voice: false,
      samples: [],
      created_at: 1_767_000_000,
      things: { person_entity: null, calendar: null, todo_list: null, playlist: null },
    };

    try {
      const { user } = renderUi(
        <VoiceEnrollSheet
          open
          person={person}
          satellites={[]}
          language="de"
          registerLiveListener={() => {}}
          copy={voiceCopy("de")}
          onClose={() => {}}
          onSaved={() => {}}
        />,
      );

      await user.click(screen.getByRole("button", { name: /Aufnahme starten/i }));
      expect(getUserMedia).toHaveBeenCalledWith({ audio: true });
      expect(startSpy).not.toHaveBeenCalled();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        value: originalMediaDevices,
        configurable: true,
      });
    }
  });

  it("omits blank secret fields on VoiceEngine save and shows configured placeholders", async () => {
    const statusWithSecrets: VoiceStatus = {
      ...sampleStatus,
      settings: {
        ...sampleStatus.settings,
        ha_token_set: true,
        stt_upstream_api_key_set: true,
      },
    };
    const patchSpy = vi.spyOn(voiceApi, "patchSettings").mockResolvedValue(statusWithSecrets.settings);
    const { user } = renderUi(
      <VoiceEngine status={statusWithSecrets} logs={[]} locale="en" copy={voiceCopy("en")} onRefresh={() => {}} />,
    );

    await user.click(screen.getByRole("tab", { name: /Speech Input \(STT\)/i }));
    expect(screen.getAllByPlaceholderText("•••••••• (saved)").length).toBe(1);
    await user.click(screen.getByRole("tab", { name: /System & Logs/i }));
    expect(screen.getAllByPlaceholderText("•••••••• (saved)").length).toBe(1);
    await user.click(screen.getByRole("button", { name: /Save/i }));
    expect(patchSpy).toHaveBeenCalledTimes(1);
    const sent = patchSpy.mock.calls[0][0];
    expect("ha_token" in sent).toBe(false);
    expect("stt_upstream_api_key" in sent).toBe(false);
  });

  it("requires confirmation before deleting a person in VoicePeople", async () => {
    const deleteSpy = vi.spyOn(voiceApi, "deletePerson").mockResolvedValue({ deleted: "p1" });
    const person: PersonSummary = {
      id: "p1",
      name: "Lars",
      color: "#4F8A6E",
      sample_count: 1,
      total_speech_s: 4.5,
      has_voice: true,
      samples: [],
      created_at: 1_767_000_000,
      things: { person_entity: null, calendar: null, todo_list: null, playlist: null },
    };

    const { user } = renderUi(
      <VoicePeople
        people={[person]}
        ha={sampleStatus.ha}
        locale="en"
        copy={voiceCopy("en")}
        onEnroll={() => {}}
        onRefresh={() => {}}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Delete Lars" }));
    expect(deleteSpy).not.toHaveBeenCalled();
    expect(await screen.findByText(/Delete person\?/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /^Delete$/i }));
    expect(deleteSpy).toHaveBeenCalledWith("p1");
  });

  it("applies tuned Replay Lab thresholds back to engine settings", async () => {
    const patchSpy = vi.spyOn(voiceApi, "patchSettings").mockResolvedValue(sampleStatus.settings);
    const { user } = renderUi(
      <VoiceSessions
        sessions={[sampleSession]}
        people={[]}
        settings={sampleStatus.settings}
        locale="en"
        copy={voiceCopy("en")}
        onRefresh={() => {}}
      />,
    );

    await user.click(screen.getByRole("button", { name: /Apply to Engine/i }));
    expect(patchSpy).toHaveBeenCalledWith({
      recognition_threshold_accurate: 0.5,
      other_voice_threshold_accurate: 0.29,
    });
  });

  it("sets overflow edge-fade attributes on VoicePage TabsList when tabs overflow horizontally", async () => {
    vi.spyOn(voiceApi, "status").mockResolvedValue(sampleStatus);
    vi.spyOn(voiceApi, "people").mockResolvedValue([]);
    vi.spyOn(voiceApi, "satellites").mockResolvedValue([]);
    vi.spyOn(voiceApi, "sessions").mockResolvedValue([sampleSession]);
    vi.spyOn(voiceApi, "logs").mockResolvedValue([]);
    vi.spyOn(voiceApi, "subscribeLive").mockImplementation(() => new Promise(() => {}));

    renderUi(<VoicePage locale="de" voiceView="people" onVoiceView={() => {}} />);
    const list = await screen.findByRole("tablist");
    Object.defineProperty(list, "scrollWidth", { configurable: true, value: 640 });
    Object.defineProperty(list, "clientWidth", { configurable: true, value: 360 });
    Object.defineProperty(list, "scrollLeft", { configurable: true, writable: true, value: 0 });
    list.dispatchEvent(new Event("scroll"));
    expect(list.dataset.overflowRight).toBe("true");
    expect(list.dataset.overflowLeft).toBeUndefined();

    list.scrollLeft = 140;
    list.dispatchEvent(new Event("scroll"));
    expect(list.dataset.overflowLeft).toBe("true");
    expect(list.dataset.overflowRight).toBe("true");

    list.scrollLeft = 280;
    list.dispatchEvent(new Event("scroll"));
    expect(list.dataset.overflowLeft).toBe("true");
    expect(list.dataset.overflowRight).toBeUndefined();
  });

  it("merges matching NLU turns and Klar Voice audio sessions onto one unified timeline", () => {
    const merged = mergeTurnsAndVoiceSessions(
      [
        {
          ts_ms: 1_767_000_002_000,
          conversation_id: "c1",
          decision: "execute",
          text: "Mach das Licht im Wohnzimmer an",
          speech: "Licht Wohnzimmer an.",
          confidence: 0.98,
          briefing: false,
          evidence_kinds: [],
          last_names: ["Wohnzimmer"],
        },
        {
          ts_ms: 1_767_000_050_000,
          conversation_id: "c2",
          decision: "chat",
          text: "Wie spät ist es?",
          speech: "Es ist 19 Uhr.",
          confidence: 1,
          briefing: false,
          evidence_kinds: [],
          last_names: [],
        },
      ],
      [
        sampleSession,
        {
          ...sampleSession,
          id: "s-rejected",
          created_at: 1_767_000_090,
          transcript: "Unbekannte Stimme",
          summary: { ...sampleSession.summary, rejected: true, speaker: null },
        },
      ],
    );

    expect(merged).toHaveLength(3);
    expect(merged[0]?.session?.id).toBe("s-rejected");
    expect(merged[0]?.turn).toBeUndefined();
    expect(merged[1]?.turn?.conversation_id).toBe("c2");
    expect(merged[1]?.session).toBeUndefined();
    expect(merged[2]?.turn?.conversation_id).toBe("c1");
    expect(merged[2]?.session?.id).toBe("s1");
  });

  it("lets operators select a discovered Home Assistant STT entity (e.g. Home Assistant Link) as upstream STT", async () => {
    const patchSpy = vi.spyOn(voiceApi, "patchSettings").mockImplementation(async (patch) => ({
      ...sampleStatus.settings,
      ...patch,
    }));
    const onRefresh = vi.fn();
    const { user } = renderUi(
      <VoiceEngine status={sampleStatus} logs={[]} locale="de" copy={voiceCopy("de")} onRefresh={onRefresh} />,
    );

    await user.click(screen.getByRole("tab", { name: /Spracheingabe \(STT\)/i }));
    const protocolSelect = screen.getByLabelText("Protokoll");
    await user.selectOptions(protocolSelect, "ha_stt");

    const haSttSelect = screen.getByLabelText("Home-Assistant-STT-Dienst") as HTMLSelectElement;
    expect(haSttSelect.value).toBe("stt.home_assistant_cloud");

    await user.click(screen.getByRole("button", { name: "Speichern" }));
    expect(patchSpy).toHaveBeenCalledWith(
      expect.objectContaining({
        stt_upstream_mode: "ha_stt",
        stt_upstream_ha_entity: "stt.home_assistant_cloud",
      }),
    );
    patchSpy.mockRestore();
  });

  it("lets operators configure and reset per-satellite recognition thresholds in VoiceSatellites", async () => {
    const sat: SatelliteView = {
      entity_id: "assist_satellite.wohnzimmer",
      name: "Wohnzimmer Satellite",
      state: "idle",
      area: "Wohnzimmer",
      voice_match_enabled: true,
      trimming_enabled: true,
      denoise_enabled: true,
      isolation_enabled: true,
      chime_cut_ms: 500,
      policy: "enrolled",
      allowed_people: [],
      eos_override: null,
      recognition_threshold_override: 0.38,
      other_voice_threshold_override: null,
      last_speaker: null,
      last_transcript: null,
      last_seen_at: null,
    };
    const patchSpy = vi.spyOn(voiceApi, "patchSatellite").mockResolvedValue(sat);
    const { user } = renderUi(
      <VoiceSatellites
        satellites={[sat]}
        people={[]}
        settings={sampleStatus.settings}
        locale="de"
        copy={voiceCopy("de")}
        onEnrollSatellite={() => {}}
        onRefresh={() => {}}
      />,
    );

    const slider = screen.getByLabelText("Wohnzimmer Satellite Erkennungs-Schwellwert") as HTMLInputElement;
    expect(slider.value).toBe("0.38");
    fireEvent.change(slider, { target: { value: "0.35" } });
    fireEvent.pointerUp(slider);
    expect(patchSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", {
      recognition_threshold_override: 0.35,
    });

    await user.click(screen.getByRole("button", { name: "Global übernehmen Erkennungs-Schwellwert" }));
    expect(patchSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", {
      recognition_threshold_override: null,
    });

    const fbSelect = screen.getByLabelText("Wohnzimmer Satellite Voice-Match-Ablehnung");
    await user.selectOptions(fbSelect, "sound");
    expect(patchSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", {
      reject_feedback_override: "sound",
    });

    const chimeSlider = screen.getByLabelText("Wohnzimmer Satellite Wakeword-Chime-Cut") as HTMLInputElement;
    expect(chimeSlider.value).toBe("500");
    fireEvent.change(chimeSlider, { target: { value: "700" } });
    fireEvent.pointerUp(chimeSlider);
    expect(patchSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", {
      chime_cut_ms: 700,
    });
    await user.click(screen.getByRole("button", { name: "Auto Wakeword-Chime-Cut" }));
    expect(patchSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", {
      chime_cut_ms: 0,
    });

    const testSpy = vi.spyOn(voiceApi, "testSatelliteFeedback").mockResolvedValue({
      ok: true,
      satellite_id: "assist_satellite.wohnzimmer",
      kind: "voice_match",
      mode: "sound",
    });
    await user.click(screen.getByRole("button", { name: "Ton testen" }));
    expect(testSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", "voice_match");
  });

  it("displays reject_reason and applies Replay Lab thresholds directly to a satellite", async () => {
    const patchSatSpy = vi.spyOn(voiceApi, "patchSatellite").mockResolvedValue({
      entity_id: "assist_satellite.wohnzimmer",
      name: "Wohnzimmer",
      state: "idle",
      voice_match_enabled: true,
      trimming_enabled: true,
      denoise_enabled: true,
      isolation_enabled: true,
      chime_cut_ms: 0,
      policy: "enrolled",
      allowed_people: [],
      recognition_threshold_override: 0.5,
      other_voice_threshold_override: 0.29,
    });
    const rejectedSession: SessionRecord = {
      ...sampleSession,
      id: "s-rej",
      transcript: "",
      summary: {
        ...sampleSession.summary,
        rejected: true,
        reject_reason: "voice did not reach recognition threshold (0.39 < 0.43)",
      },
    };
    const { user } = renderUi(
      <VoiceSessions
        sessions={[rejectedSession]}
        people={[]}
        settings={sampleStatus.settings}
        locale="en"
        copy={voiceCopy("en")}
        onRefresh={() => {}}
      />,
    );

    expect(screen.getByText(/0\.39 < 0\.43/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Apply to Satellite/i }));
    expect(patchSatSpy).toHaveBeenCalledWith("assist_satellite.wohnzimmer", {
      recognition_threshold_override: 0.5,
      other_voice_threshold_override: 0.29,
    });
  });

  it("handles missing navigator.mediaDevices in VoiceTtsClonePanel without throwing getUserMedia error", async () => {
    const originalMediaDevices = navigator.mediaDevices;
    Object.defineProperty(navigator, "mediaDevices", {
      value: undefined,
      configurable: true,
    });
    try {
      const { user } = renderUi(
        <VoiceTtsClonePanel
          activeCaps={{
            engine: "neutts_mini",
            model: "neutts-mini",
            supports_standard_voices: true,
            supports_voice_cloning: true,
            supports_voice_design: false,
            supports_streaming: true,
            supports_speed: true,
          }}
          resolvedEngine="neutts_mini"
          form={sampleStatus.settings}
          msg={deMessages}
          de={true}
          testText="Hallo Klar"
          onQuickSwitch={() => {}}
          onPlayBlob={async () => {}}
          onSaved={() => {}}
        />,
      );
      // Defaults away from mic when mediaDevices is absent, and clicking Mikrofon shows helpful HTTPS notice.
      expect(screen.getByRole("button", { name: /WAV-Datei wählen/i })).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: /Mikrofon/i }));
      expect(screen.getByText(/Browser-Mikrofon erfordert HTTPS oder localhost/i)).toBeInTheDocument();
    } finally {
      Object.defineProperty(navigator, "mediaDevices", {
        value: originalMediaDevices,
        configurable: true,
      });
    }
  });

  it("exposes configurable TTS Answer LRU Cache settings (max entries, RAM MB, TTL) and saves them", async () => {
    const patchSpy = vi.spyOn(voiceApi, "patchSettings").mockImplementation(async (patch) => ({
      ...sampleStatus.settings,
      ...patch,
    }));
    const { user } = renderUi(
      <VoiceEngine status={sampleStatus} logs={[]} locale="de" copy={voiceCopy("de")} onRefresh={() => {}} />,
    );
    await user.click(screen.getByRole("tab", { name: /Sprachausgabe \(TTS\)/i }));
    await user.click(screen.getByRole("button", { name: "512" }));
    await user.click(screen.getByRole("button", { name: "64M" }));
    await user.selectOptions(screen.getByLabelText("Lebensdauer (TTL)"), "3600");
    await user.click(screen.getByRole("button", { name: "Speichern" }));
    expect(patchSpy).toHaveBeenCalledWith(
      expect.objectContaining({
        tts_cache_max_entries: 512,
        tts_cache_max_mb: 64,
        tts_cache_ttl_s: 3600,
      }),
    );
    patchSpy.mockRestore();
  });

  it("renders Smartphone & Browser Assist card and auto-matches LED ring entity in VoiceSatellites", async () => {
    const hwSat: SatelliteView = {
      entity_id: "assist_satellite.satellite1_db12c8_assist_satellit",
      name: "Wohnzimmer Satellite",
      state: "idle",
      area: "Wohnzimmer",
      voice_match_enabled: true,
      trimming_enabled: true,
      denoise_enabled: true,
      isolation_enabled: true,
      chime_cut_ms: 0,
      policy: "groups",
      allowed_people: [],
      allowed_groups: [],
      eos_override: "turbo",
      recognition_threshold_override: null,
      other_voice_threshold_override: null,
      led_indicator_enabled: false,
      led_entity: null,
      led_effect: "breathe",
      last_speaker: null,
      last_transcript: null,
      last_seen_at: null,
    };
    const appSat: SatelliteView = {
      ...hwSat,
      entity_id: "assist_satellite.default",
      name: "Smartphone & Browser Assist",
      area: null,
      policy: "anyone",
      eos_override: null,
    };
    const lights = [
      { entity_id: "light.kuche", name: "Küche Licht", state: "off" },
      { entity_id: "light.satellite1_db12c8_led_ring", name: "Wohnzimmer Satellite LED Ring", state: "off" },
    ];
    const patchSpy = vi.spyOn(voiceApi, "patchSatellite").mockResolvedValue(hwSat);
    const { user } = renderUi(
      <VoiceSatellites
        satellites={[hwSat, appSat]}
        people={[]}
        haLights={lights}
        settings={sampleStatus.settings}
        locale="de"
        copy={voiceCopy("de")}
        onEnrollSatellite={() => {}}
        onRefresh={() => {}}
      />,
    );

    expect(screen.getByText("Smartphone & Browser Assist")).toBeInTheDocument();
    expect(screen.getByText("App / Browser")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Stimme im Browser trainieren/i })).toBeInTheDocument();

    const ledTabs = screen.getAllByRole("tab", { name: /LED-Farbe/i });
    await user.click(ledTabs[0]);
    const ledSwitch = screen.getByRole("switch", { name: /Wohnzimmer Satellite.*LED/i });
    await user.click(ledSwitch);
    expect(patchSpy).toHaveBeenCalledWith("assist_satellite.satellite1_db12c8_assist_satellit", {
      led_indicator_enabled: true,
      led_entity: "light.satellite1_db12c8_led_ring",
    });
    patchSpy.mockRestore();
  });
});
