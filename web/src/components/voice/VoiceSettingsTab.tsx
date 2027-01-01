import { useCallback, useEffect, useState } from "react";
import { Card, CardContent } from "@/components/ui/card";
import { dictionaries, ensureLocale, matchLocale, type Messages } from "../../i18n";
import { VoiceEngine } from "./VoiceEngine";
import { voiceApi, type VoiceDownloadProgress, type VoiceLogEntry, type VoiceStatus } from "./voiceApi";
import { voiceCopy } from "./voiceCopy";

/**
 * Self-contained Klar Voice Engine & ONNX Model Manager view mounted inside
 * Klar NLU Settings (`#/settings/klar_voice`).
 */
export function VoiceSettingsTab({ locale }: { locale: string }) {
  const copy = voiceCopy(locale);
  const [messages, setMessages] = useState<Messages>(
    () => dictionaries[matchLocale(locale) || "en"] || dictionaries.en,
  );
  const [status, setStatus] = useState<VoiceStatus | null>(null);
  const [logs, setLogs] = useState<VoiceLogEntry[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    let active = true;
    void ensureLocale(locale).then((m) => {
      if (active) setMessages(m);
    });
    return () => {
      active = false;
    };
  }, [locale]);

  const refresh = useCallback(async () => {
    try {
      const [st, lgs] = await Promise.all([voiceApi.status(), voiceApi.logs(100)]);
      setStatus(st);
      setLogs(lgs);
      setError("");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    let active = true;
    void Promise.resolve().then(() => {
      if (active) void refresh();
    });
    return () => {
      active = false;
    };
  }, [refresh]);

  useEffect(() => {
    const ctrl = new AbortController();
    let timer: number | null = null;
    const connect = () => {
      if (ctrl.signal.aborted) return;
      voiceApi
        .subscribeLive((ev) => {
          if (ev.event === "model_progress") {
            const key = typeof ev.data?.key === "string" ? ev.data.key : null;
            const prog = ev.data?.progress as VoiceDownloadProgress | undefined;
            if (key && prog) {
              setStatus((prev) =>
                prev ? { ...prev, models: prev.models.map((m) => (m.key === key ? { ...m, progress: prog } : m)) } : prev,
              );
            }
            return;
          }
          if (ev.event === "model_ready" || ev.event === "model_deleted" || ev.event === "ha_sync") {
            void refresh();
          }
        }, ctrl.signal)
        .catch(() => {
          if (!ctrl.signal.aborted) timer = window.setTimeout(connect, 4000);
        });
    };
    connect();
    return () => {
      if (timer !== null) window.clearTimeout(timer);
      ctrl.abort();
    };
  }, [refresh]);

  if (error) {
    return (
      <Card className="border-destructive/50">
        <CardContent className="py-4 text-sm text-destructive">{error}</CardContent>
      </Card>
    );
  }
  if (!status) {
    return (
      <Card>
        <CardContent className="py-8 text-sm text-muted-foreground">{copy.loadingVoice}</CardContent>
      </Card>
    );
  }

  return (
    <div className="voice-studio">
      <VoiceEngine status={status} logs={logs} locale={locale} copy={copy} msg={messages} onRefresh={() => void refresh()} />
    </div>
  );
}
