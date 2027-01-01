import { GaugeIcon, PlayIcon, SparklesIcon, Trash2Icon, Volume2Icon, ZapIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import type { Messages } from "../../i18n";
import {
  voiceApi,
  type BenchmarkReport,
  type SttAccelerator,
  type TtsEngineKind,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";

export function VoiceBenchmarkTtsCard({
  status,
  form,
  setField,
  msg,
  de,
  onRefresh,
}: {
  status: VoiceStatus;
  form: VoiceSettings;
  setField: <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => void;
  msg: Messages;
  de: boolean;
  onRefresh: () => void;
}) {
  const [bench, setBench] = useState<BenchmarkReport | null>(status.last_benchmark ?? null);
  const [running, setRunning] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [testText, setTestText] = useState(
    de ? "Das Licht im Wohnzimmer ist eingeschaltet." : "The living room light is now turned on.",
  );
  const [lastPlayInfo, setLastPlayInfo] = useState<string | null>(null);

  const runBench = async (apply: boolean) => {
    setRunning(true);
    try {
      const report = await voiceApi.runBenchmark({
        run_stt: true,
        run_tts: true,
        apply,
        language: form.default_language || "de",
      });
      setBench(report);
      toast.success(
        apply
          ? de
            ? "Auto-Benchmark abgeschlossen & schnellste Engines aktiviert"
            : "Auto-benchmark complete & fastest engines selected"
          : de
            ? "Hardware-Benchmark abgeschlossen"
            : "Hardware benchmark complete",
      );
      if (apply) onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  const testSpeak = async () => {
    if (!testText.trim()) return;
    setSpeaking(true);
    try {
      const res = await voiceApi.synthesizeTts({
        text: testText.trim(),
        engine: form.tts_engine || "auto",
        voice: form.tts_voice || undefined,
        language: form.default_language || "de",
        speed: form.tts_speed ?? 1.05,
        accelerator: form.tts_accelerator || "auto",
      });
      setLastPlayInfo(`${res.engine} · TTFB ${res.ttfbMs}ms · Total ${res.totalMs}ms · cache=${res.cache}`);
      const url = URL.createObjectURL(res.blob);
      const audio = new Audio(url);
      audio.onended = () => URL.revokeObjectURL(url);
      await audio.play();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSpeaking(false);
    }
  };

  const ttsStatus = status.tts;

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      {/* Auto-Benchmark & Auto-Select (CPU / GPU / NPU / Hybrid) */}
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <GaugeIcon className="size-4 text-primary" />
                {msg.voiceBenchTitle}
              </CardTitle>
              <CardDescription>{msg.voiceBenchDesc}</CardDescription>
            </div>
            {bench ? (
              <Badge variant="outline" className="mono text-[11px] border-emerald-500/40 bg-emerald-500/10 text-emerald-300">
                ~{bench.recommendation.estimated_voice_pipeline_ms} ms
              </Badge>
            ) : null}
          </div>
        </CardHeader>
        <CardContent className="flex flex-col gap-3 text-xs">
          <div className="flex flex-wrap gap-2">
            <Button type="button" size="sm" variant="outline" disabled={running} onClick={() => void runBench(false)}>
              <GaugeIcon className="size-3.5" />
              {running ? msg.voiceBenchRunning : msg.voiceBenchRun}
            </Button>
            <Button type="button" size="sm" disabled={running} onClick={() => void runBench(true)}>
              <SparklesIcon className="size-3.5" />
              {msg.voiceBenchAutoSelect}
            </Button>
          </div>

          {bench ? (
            <div className="flex flex-col gap-2.5">
              <div className="rounded-lg border border-primary/30 bg-primary/5 p-2.5 flex flex-col gap-1">
                <span className="font-semibold text-foreground">{msg.voiceBenchRec}</span>
                <span className="text-[11px] text-muted-foreground">
                  <strong className="text-foreground">STT:</strong> {bench.recommendation.stt_reason}
                </span>
                <span className="text-[11px] text-muted-foreground">
                  <strong className="text-foreground">TTS:</strong> {bench.recommendation.tts_reason}
                </span>
              </div>

              {bench.stt_candidates.length > 0 ? (
                <div className="flex flex-col gap-1">
                  <span className="font-medium text-muted-foreground">STT ({bench.stt_candidates.length})</span>
                  {bench.stt_candidates.slice(0, 6).map((c) => (
                    <div
                      key={c.id}
                      className="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-background/60 px-2.5 py-1.5"
                    >
                      <span className="truncate font-medium">
                        {c.model} <span className="text-muted-foreground">({c.device_class.toUpperCase()})</span>
                      </span>
                      <span className="mono text-[11px] shrink-0">
                        {c.ok ? `${c.warm_ms} ms · RTF ${c.rtf}` : de ? "Fehler" : "Error"}
                      </span>
                    </div>
                  ))}
                </div>
              ) : null}

              {bench.tts_candidates.length > 0 ? (
                <div className="flex flex-col gap-1">
                  <span className="font-medium text-muted-foreground">TTS ({bench.tts_candidates.length})</span>
                  {bench.tts_candidates.slice(0, 6).map((c) => (
                    <div
                      key={c.id}
                      className="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-background/60 px-2.5 py-1.5"
                    >
                      <span className="truncate font-medium">
                        {c.model} <span className="text-muted-foreground">({c.voice} · {c.device_class.toUpperCase()})</span>
                      </span>
                      <span className="mono text-[11px] shrink-0">
                        {c.ok ? `TTFB ${c.ttfb_ms} ms · ${c.total_ms} ms` : de ? "Fehler" : "Error"}
                      </span>
                    </div>
                  ))}
                </div>
              ) : null}
            </div>
          ) : (
            <p className="text-[11px] text-muted-foreground m-0">{msg.voiceBenchEmpty}</p>
          )}
        </CardContent>
      </Card>

      {/* Unified Rust TTS Inference Engine (Kokoro / NeuTTS-Mini / MingTTS / QwenTTS) */}
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <Volume2Icon className="size-4 text-primary" />
                {msg.voiceTtsTitle}
              </CardTitle>
              <CardDescription>{msg.voiceTtsDesc}</CardDescription>
            </div>
            {ttsStatus ? (
              <Badge variant="outline" className="mono text-[11px]">
                {ttsStatus.active_engine} · {ttsStatus.cache_hits} hits
              </Badge>
            ) : null}
          </div>
        </CardHeader>
        <CardContent className="flex flex-col gap-3 text-xs">
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{msg.voiceTtsEngine}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={form.tts_engine || "auto"}
                onChange={(e) => setField("tts_engine", e.target.value as TtsEngineKind)}
              >
                <option value="auto">Auto (fastest verified)</option>
                <option value="neutts_mini">NeuTTS-Mini (Streaming · Ultra-Low TTFB)</option>
                <option value="ming_tts">MingTTS (ming-tts / ming3-audio-tts)</option>
                <option value="kokoro">Kokoro 82M ONNX (In-Process Rust)</option>
                <option value="qwentts">QwenTTS / Qwen3-TTS</option>
              </select>
            </label>
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{msg.voiceTtsAccel}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={form.tts_accelerator || "auto"}
                onChange={(e) => setField("tts_accelerator", e.target.value as SttAccelerator)}
              >
                <option value="auto">Auto</option>
                <option value="gpu">GPU</option>
                <option value="npu">NPU</option>
                <option value="hybrid">Hybrid</option>
                <option value="cpu">CPU</option>
              </select>
            </label>
          </div>

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-voice" className="text-muted-foreground font-medium">
                {msg.voiceTtsVoice}
              </label>
              <Input
                id="voice-tts-voice"
                value={form.tts_voice ?? "felix"}
                onChange={(e) => setField("tts_voice", e.target.value)}
                placeholder="felix / lena / martin"
              />
            </div>
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-model" className="text-muted-foreground font-medium">
                {msg.voiceTtsModel}
              </label>
              <Input
                id="voice-tts-model"
                value={form.tts_model ?? "neutts-mini"}
                onChange={(e) => setField("tts_model", e.target.value)}
                placeholder="neutts-mini / ming-tts"
              />
            </div>
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-speed" className="text-muted-foreground font-medium">
                {msg.voiceTtsSpeed}
              </label>
              <Input
                id="voice-tts-speed"
                type="number"
                step="0.05"
                min="0.5"
                max="2.0"
                value={Math.round((form.tts_speed ?? 1.05) * 100) / 100}
                onChange={(e) => setField("tts_speed", Math.max(0.5, Math.min(2.0, Number(e.target.value) || 1.0)))}
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-upstream-url" className="text-muted-foreground font-medium">
                audio.cpp / TTS Endpoint URL
              </label>
              <Input
                id="voice-tts-upstream-url"
                value={form.tts_upstream_url ?? "http://127.0.0.1:8092/v1"}
                onChange={(e) => setField("tts_upstream_url", e.target.value)}
              />
            </div>
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-qwen-url" className="text-muted-foreground font-medium">
                QwenTTS URL (optional)
              </label>
              <Input
                id="voice-tts-qwen-url"
                value={form.tts_qwen_url ?? ""}
                onChange={(e) => setField("tts_qwen_url", e.target.value)}
                placeholder="http://127.0.0.1:8093/v1"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <div className="flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2">
              <label htmlFor="voice-tts-streaming" className="cursor-pointer">
                {msg.voiceTtsStreaming}
              </label>
              <Switch
                id="voice-tts-streaming"
                checked={form.tts_streaming ?? true}
                onCheckedChange={(v) => setField("tts_streaming", v)}
              />
            </div>
            <div className="flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2">
              <label htmlFor="voice-tts-cache" className="cursor-pointer">
                {msg.voiceTtsCache}
              </label>
              <Switch
                id="voice-tts-cache"
                checked={form.tts_cache_enabled ?? true}
                onCheckedChange={(v) => setField("tts_cache_enabled", v)}
              />
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2 border-t border-border/60 pt-2.5">
            <Input
              className="flex-1 min-w-[180px]"
              value={testText}
              onChange={(e) => setTestText(e.target.value)}
              placeholder={msg.voiceTtsSpeak}
            />
            <Button type="button" size="sm" disabled={speaking} onClick={() => void testSpeak()}>
              <PlayIcon className="size-3.5" />
              {speaking ? "…" : msg.voiceTtsSpeak}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              title={de ? "TTS-Cache leeren" : "Clear TTS cache"}
              onClick={() => void voiceApi.clearTtsCache().then(() => { toast.success("Cache cleared"); onRefresh(); })}
            >
              <Trash2Icon className="size-3.5" />
            </Button>
          </div>
          {lastPlayInfo ? (
            <span className="mono text-[11px] text-cyan-300 flex items-center gap-1">
              <ZapIcon className="size-3" /> {lastPlayInfo}
            </span>
          ) : null}
        </CardContent>
      </Card>
    </div>
  );
}
