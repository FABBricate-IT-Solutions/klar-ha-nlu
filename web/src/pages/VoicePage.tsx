import { AudioLinesIcon, CpuIcon, MicIcon, RadioIcon, RefreshCwIcon, UsersIcon, WavesIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { VoiceEngine } from "../components/voice/VoiceEngine";
import { VoiceEnrollSheet } from "../components/voice/VoiceEnrollSheet";
import { VoiceOverview } from "../components/voice/VoiceOverview";
import { VoicePeople } from "../components/voice/VoicePeople";
import { VoiceSatellites } from "../components/voice/VoiceSatellites";
import { VoiceSessions } from "../components/voice/VoiceSessions";
import {
  voiceApi,
  type PersonSummary,
  type SatelliteView,
  type SessionRecord,
  type VoiceLiveEnvelope,
  type VoiceLogEntry,
  type VoiceStatus,
} from "../components/voice/voiceApi";
import { voiceCopy } from "../components/voice/voiceCopy";
import type { VoiceView } from "../types";

export function VoicePage({
  locale,
  voiceView,
  onVoiceView,
}: {
  locale: string;
  voiceView: VoiceView;
  onVoiceView: (view: VoiceView) => void;
}) {
  const copy = voiceCopy(locale);
  const [status, setStatus] = useState<VoiceStatus | null>(null);
  const [people, setPeople] = useState<PersonSummary[]>([]);
  const [satellites, setSatellites] = useState<SatelliteView[]>([]);
  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [logs, setLogs] = useState<VoiceLogEntry[]>([]);
  const [live, setLive] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [feed, setFeed] = useState<VoiceLiveEnvelope[]>([]);
  const [enrollTarget, setEnrollTarget] = useState<{ person: PersonSummary; satelliteId?: string } | null>(null);
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const [error, setError] = useState("");
  const enrollListenerRef = useRef<((ev: VoiceLiveEnvelope) => void) | null>(null);
  const registerLiveListener = useCallback((fn: ((ev: VoiceLiveEnvelope) => void) | null) => {
    enrollListenerRef.current = fn;
  }, []);

  const refreshAll = useCallback(async (showSpinner = false) => {
    if (showSpinner) setRefreshing(true);
    try {
      const [st, ppl, sats, sess, lgs] = await Promise.all([
        voiceApi.status(),
        voiceApi.people(),
        voiceApi.satellites(),
        voiceApi.sessions(60),
        voiceApi.logs(100),
      ]);
      setStatus(st);
      setPeople(ppl);
      setSatellites(sats);
      setSessions(sess);
      setLogs(lgs);
      setError("");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      if (showSpinner) setRefreshing(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    void Promise.resolve().then(() => {
      if (active) void refreshAll();
    });
    return () => {
      active = false;
    };
  }, [refreshAll]);

  useEffect(() => {
    const ctrl = new AbortController();
    let timer: number | null = null;
    let attempt = 0;

    const connect = () => {
      if (ctrl.signal.aborted) return;
      voiceApi
        .subscribeLive(
          (ev) => {
            attempt = 0;
            setLive(true);
            enrollListenerRef.current?.(ev);
            setFeed((prev) => [ev, ...prev].slice(0, 60));
            if (
              ev.event === "session_created" ||
              ev.event === "satellite_state" ||
              ev.event === "speaker" ||
              ev.event === "model_ready" ||
              ev.event === "model_progress" ||
              ev.event === "ha_sync"
            ) {
              void refreshAll();
            }
          },
          ctrl.signal,
          () => {
            attempt = 0;
            setLive(true);
          },
        )
        .catch(() => {
          if (ctrl.signal.aborted) return;
          setLive(false);
          timer = window.setTimeout(connect, Math.min(10_000, 1000 * Math.pow(2, attempt++)));
        });
    };

    connect();
    return () => {
      if (timer !== null) window.clearTimeout(timer);
      ctrl.abort();
    };
  }, [refreshAll]);

  const openSatEnroll = (satelliteId: string) => {
    const first = people[0];
    if (!first) {
      onVoiceView("people");
      return;
    }
    setEnrollTarget({ person: first, satelliteId });
  };

  const openSessionDetail = (sessionId: string) => {
    setSelectedSessionId(sessionId);
    onVoiceView("sessions");
  };

  const quickEnrollPerson = people.find((p) => !p.has_voice) ?? people[0] ?? null;

  return (
    <div className="page voice-studio">
      <section className="voice-hero">
        <div className="flex flex-col gap-1.5 min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="voice-hero-icon" aria-hidden="true">
              <AudioLinesIcon className="size-5" />
            </span>
            <h1 className="text-2xl font-semibold tracking-tight">{copy.title}</h1>
            <Badge
              variant="outline"
              className={`gap-1.5 text-xs ${
                live ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-400" : "text-muted-foreground"
              }`}
            >
              <span className={`size-2 rounded-full ${live ? "bg-emerald-500 animate-pulse" : "bg-muted-foreground"}`} />
              {live ? copy.liveConnected : copy.liveReconnecting}
            </Badge>
            {status?.health.wyoming_stt_addr ? (
              <Badge variant="outline" className="mono text-[11px] text-muted-foreground hidden sm:inline-flex">
                tcp://{status.health.wyoming_stt_addr}
              </Badge>
            ) : null}
          </div>
          <p className="text-sm text-muted-foreground max-w-2xl">{copy.subtitle}</p>
        </div>

        <div className="flex flex-wrap items-center gap-2 shrink-0">
          {quickEnrollPerson ? (
            <Button type="button" size="sm" onClick={() => setEnrollTarget({ person: quickEnrollPerson })}>
              <MicIcon className="size-3.5" />
              {copy.enrollVoice}
            </Button>
          ) : null}
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => void refreshAll(true)}
            disabled={refreshing}
          >
            <RefreshCwIcon className={`size-3.5 ${refreshing ? "animate-spin" : ""}`} />
            <span className="sr-only sm:not-sr-only">{locale.toLowerCase().startsWith("de") ? "Aktualisieren" : "Refresh"}</span>
          </Button>
        </div>
      </section>

      {error ? (
        <Card className="border-destructive/50">
          <CardContent className="py-4 text-sm text-destructive">{error}</CardContent>
        </Card>
      ) : null}

      {!status && !error ? (
        <Card>
          <CardContent className="py-8 text-sm text-muted-foreground">Loading Klar Voice…</CardContent>
        </Card>
      ) : null}

      {status ? (
        <Tabs value={voiceView} onValueChange={(v) => onVoiceView(v as VoiceView)}>
          <TabsList className="mb-5 flex-wrap h-auto p-1 gap-1">
            <TabsTrigger value="overview" className="gap-1.5">
              <MicIcon className="size-3.5" />
              <span>{copy.tabOverview}</span>
            </TabsTrigger>
            <TabsTrigger value="people" className="gap-1.5">
              <UsersIcon className="size-3.5" />
              <span>{copy.tabPeople}</span>
              <span className="voice-tab-count">{people.length}</span>
            </TabsTrigger>
            <TabsTrigger value="satellites" className="gap-1.5">
              <RadioIcon className="size-3.5" />
              <span>{copy.tabSatellites}</span>
              <span className="voice-tab-count">{satellites.length}</span>
            </TabsTrigger>
            <TabsTrigger value="sessions" className="gap-1.5">
              <WavesIcon className="size-3.5" />
              <span>{copy.tabSessions}</span>
              <span className="voice-tab-count">{sessions.length}</span>
            </TabsTrigger>
            <TabsTrigger value="engine" className="gap-1.5">
              <CpuIcon className="size-3.5" />
              <span>{copy.tabEngine}</span>
            </TabsTrigger>
          </TabsList>

          <TabsContent value="overview">
            <VoiceOverview
              status={status}
              sessions={sessions}
              feed={feed}
              locale={locale}
              copy={copy}
              onOpenView={onVoiceView}
              onOpenSession={openSessionDetail}
              onRefresh={() => void refreshAll()}
            />
          </TabsContent>
          <TabsContent value="people">
            <VoicePeople
              people={people}
              ha={status.ha}
              locale={locale}
              copy={copy}
              onEnroll={(person) => setEnrollTarget({ person })}
              onRefresh={() => void refreshAll()}
            />
          </TabsContent>
          <TabsContent value="satellites">
            <VoiceSatellites
              satellites={satellites}
              people={people}
              locale={locale}
              copy={copy}
              onEnrollSatellite={openSatEnroll}
              onRefresh={() => void refreshAll()}
            />
          </TabsContent>
          <TabsContent value="sessions">
            <VoiceSessions
              key={selectedSessionId ?? "default"}
              sessions={sessions}
              people={people}
              initialSelectedId={selectedSessionId}
              locale={locale}
              copy={copy}
              onRefresh={() => void refreshAll()}
            />
          </TabsContent>
          <TabsContent value="engine">
            <VoiceEngine status={status} logs={logs} locale={locale} copy={copy} onRefresh={() => void refreshAll()} />
          </TabsContent>
        </Tabs>
      ) : null}

      <VoiceEnrollSheet
        key={enrollTarget ? `${enrollTarget.person.id}-${enrollTarget.satelliteId || ""}` : "closed"}
        open={Boolean(enrollTarget)}
        person={enrollTarget?.person ?? null}
        satellites={satellites}
        language={status?.settings.default_language || locale}
        initialSatelliteId={enrollTarget?.satelliteId}
        registerLiveListener={registerLiveListener}
        copy={copy}
        onClose={() => setEnrollTarget(null)}
        onSaved={() => void refreshAll()}
      />
    </div>
  );
}

export { AudioLinesIcon };
