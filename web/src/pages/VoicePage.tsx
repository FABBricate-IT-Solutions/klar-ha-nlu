import { AudioLinesIcon, CpuIcon, MicIcon, RadioIcon, UsersIcon, WavesIcon } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Badge } from "@/components/ui/badge";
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
  const [feed, setFeed] = useState<VoiceLiveEnvelope[]>([]);
  const [enrollTarget, setEnrollTarget] = useState<{ person: PersonSummary; satelliteId?: string } | null>(null);
  const [error, setError] = useState("");
  const enrollListenerRef = useRef<((ev: VoiceLiveEnvelope) => void) | null>(null);
  const registerLiveListener = useCallback((fn: ((ev: VoiceLiveEnvelope) => void) | null) => {
    enrollListenerRef.current = fn;
  }, []);

  const refreshAll = useCallback(async () => {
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
            setFeed((prev) => [ev, ...prev].slice(0, 40));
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

  return (
    <div className="page voice-studio">
      <section className="hero">
        <div className="flex flex-col gap-1.5">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1>{copy.title}</h1>
            <Badge variant={live ? "secondary" : "outline"} className="gap-1.5 text-xs">
              <span className={`size-2 rounded-full ${live ? "bg-emerald-500 animate-pulse" : "bg-muted-foreground"}`} />
              {live ? copy.liveConnected : copy.liveReconnecting}
            </Badge>
          </div>
          <p className="muted">{copy.subtitle}</p>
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
          <TabsList className="mb-4 flex-wrap">
            <TabsTrigger value="overview"><MicIcon className="mr-1.5 size-3.5" />{copy.tabOverview}</TabsTrigger>
            <TabsTrigger value="people"><UsersIcon className="mr-1.5 size-3.5" />{copy.tabPeople} ({people.length})</TabsTrigger>
            <TabsTrigger value="satellites"><RadioIcon className="mr-1.5 size-3.5" />{copy.tabSatellites} ({satellites.length})</TabsTrigger>
            <TabsTrigger value="sessions"><WavesIcon className="mr-1.5 size-3.5" />{copy.tabSessions} ({sessions.length})</TabsTrigger>
            <TabsTrigger value="engine"><CpuIcon className="mr-1.5 size-3.5" />{copy.tabEngine}</TabsTrigger>
          </TabsList>

          <TabsContent value="overview">
            <VoiceOverview status={status} feed={feed} copy={copy} onOpenView={onVoiceView} onRefresh={() => void refreshAll()} />
          </TabsContent>
          <TabsContent value="people">
            <VoicePeople
              people={people}
              ha={status.ha}
              copy={copy}
              onEnroll={(person) => setEnrollTarget({ person })}
              onRefresh={() => void refreshAll()}
            />
          </TabsContent>
          <TabsContent value="satellites">
            <VoiceSatellites
              satellites={satellites}
              people={people}
              copy={copy}
              onEnrollSatellite={openSatEnroll}
              onRefresh={() => void refreshAll()}
            />
          </TabsContent>
          <TabsContent value="sessions">
            <VoiceSessions sessions={sessions} people={people} copy={copy} onRefresh={() => void refreshAll()} />
          </TabsContent>
          <TabsContent value="engine">
            <VoiceEngine status={status} logs={logs} copy={copy} onRefresh={() => void refreshAll()} />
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
