import { MicIcon, RadioIcon, ShieldIcon } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";
import { voiceApi, type AccessPolicy, type PersonSummary, type SatelliteView } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoiceSatellites({
  satellites,
  people,
  copy,
  onEnrollSatellite,
  onRefresh,
}: {
  satellites: SatelliteView[];
  people: PersonSummary[];
  copy: VoiceCopy;
  onEnrollSatellite: (satelliteId: string) => void;
  onRefresh: () => void;
}) {
  const patch = async (entityId: string, body: Partial<SatelliteView>) => {
    try {
      await voiceApi.patchSatellite(entityId, body);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  if (satellites.length === 0) {
    return (
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <RadioIcon className="size-4 text-muted-foreground" />
            {copy.satellitesEmpty}
          </CardTitle>
          <CardDescription>{copy.satellitesHint}</CardDescription>
        </CardHeader>
      </Card>
    );
  }

  return (
    <div className="grid gap-4 lg:grid-cols-2">
      {satellites.map((sat) => {
        const listening = sat.state === "listening";
        const toggleAllowed = (pid: string) => {
          const next = sat.allowed_people.includes(pid)
            ? sat.allowed_people.filter((x) => x !== pid)
            : [...sat.allowed_people, pid];
          void patch(sat.entity_id, { allowed_people: next });
        };

        return (
          <Card key={sat.entity_id} className={listening ? "border-emerald-500/60 shadow-sm" : ""}>
            <CardHeader className="pb-3">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <CardTitle className="flex items-center gap-2 text-base">
                    <span
                      className={`size-2.5 rounded-full ${
                        listening ? "bg-emerald-500 animate-pulse" : sat.state === "unavailable" ? "bg-rose-500" : "bg-muted-foreground/50"
                      }`}
                    />
                    <span>{sat.name}</span>
                    <Badge variant={listening ? "default" : "outline"} className="text-[11px]">{sat.state}</Badge>
                  </CardTitle>
                  <CardDescription className="mono text-xs">{sat.entity_id}</CardDescription>
                </div>
                <Button type="button" size="sm" variant="outline" onClick={() => onEnrollSatellite(sat.entity_id)}>
                  <MicIcon className="size-3.5" />
                  {copy.enrollViaSat}
                </Button>
              </div>
            </CardHeader>

            <CardContent className="flex flex-col gap-3.5 text-sm">
              {sat.last_speaker?.name || sat.last_transcript ? (
                <div className="rounded-lg border border-border/60 bg-muted/20 px-3 py-2 text-xs flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    {sat.last_speaker?.name ? (
                      <Badge variant="secondary" className="gap-1.5">
                        <span
                          className="size-2 rounded-full"
                          style={{ background: sat.last_speaker.color || "var(--primary)" }}
                        />
                        {sat.last_speaker.name}
                      </Badge>
                    ) : null}
                    {sat.last_transcript ? <span className="text-foreground/90">“{sat.last_transcript}”</span> : null}
                  </div>
                </div>
              ) : null}

              <div className="grid gap-2.5 sm:grid-cols-2">
                <ToggleRow
                  label={copy.voiceMatch}
                  checked={sat.voice_match_enabled}
                  onChange={(v) => void patch(sat.entity_id, { voice_match_enabled: v })}
                />
                <ToggleRow
                  label={copy.voxlockIsolation}
                  checked={sat.isolation_enabled}
                  onChange={(v) => void patch(sat.entity_id, { isolation_enabled: v })}
                />
                <ToggleRow
                  label={copy.trimming}
                  checked={sat.trimming_enabled}
                  onChange={(v) => void patch(sat.entity_id, { trimming_enabled: v })}
                />
                <ToggleRow
                  label={copy.denoise}
                  checked={sat.denoise_enabled}
                  onChange={(v) => void patch(sat.entity_id, { denoise_enabled: v })}
                />
              </div>

              <div className="grid gap-3 sm:grid-cols-2 text-xs">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground flex items-center gap-1">
                    <ShieldIcon className="size-3" /> {copy.policyLabel}
                  </span>
                  <select
                    className="h-9 rounded-md border border-input bg-background px-2.5 text-xs"
                    value={sat.policy}
                    onChange={(e) => void patch(sat.entity_id, { policy: e.target.value as AccessPolicy })}
                  >
                    <option value="anyone">{copy.policyAnyone}</option>
                    <option value="enrolled">{copy.policyEnrolled}</option>
                    <option value="people">{copy.policyPeople}</option>
                  </select>
                </label>

                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground">{copy.eosLabel}</span>
                  <select
                    className="h-9 rounded-md border border-input bg-background px-2.5 text-xs"
                    value={sat.eos_override ?? ""}
                    onChange={(e) =>
                      void patch(sat.entity_id, {
                        eos_override: (e.target.value || null) as "default" | "relaxed" | null,
                      })
                    }
                  >
                    <option value="">{copy.eosInherit}</option>
                    <option value="default">{copy.eosDefault}</option>
                    <option value="relaxed">{copy.eosRelaxed}</option>
                  </select>
                </label>
              </div>

              {sat.policy === "people" ? (
                <div className="flex flex-wrap gap-1.5">
                  {people.map((p) => {
                    const active = sat.allowed_people.includes(p.id);
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => toggleAllowed(p.id)}
                        className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs transition ${
                          active
                            ? "border-primary bg-primary/15 text-foreground"
                            : "border-border text-muted-foreground hover:border-foreground/40"
                        }`}
                      >
                        <span className="size-2 rounded-full" style={{ background: p.color }} />
                        {p.name}
                      </button>
                    );
                  })}
                </div>
              ) : null}
            </CardContent>
          </Card>
        );
      })}
    </div>
  );
}

function ToggleRow({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <label className="voice-toggle flex items-center justify-between gap-2 rounded-lg border border-border/60 px-2.5 py-2 text-xs cursor-pointer">
      <span>{label}</span>
      <Switch checked={checked} onCheckedChange={onChange} />
    </label>
  );
}
