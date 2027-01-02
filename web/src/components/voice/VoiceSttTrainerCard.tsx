import { BrainCircuitIcon, CheckCircle2Icon, PlusIcon, SparklesIcon, Trash2Icon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import type { Messages } from "../../i18n";
import { voiceApi, type AsrBoostVerifyReport, type VoiceSettings, type VoiceStatus } from "./voiceApi";

export function VoiceSttTrainerCard({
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
  const [training, setTraining] = useState(false);
  const [verifying, setVerifying] = useState(false);
  const [heard, setHeard] = useState("");
  const [target, setTarget] = useState("");
  const [boostReport, setBoostReport] = useState<AsrBoostVerifyReport | null>(null);
  const trainer = status.stt_trainer;

  const triggerAutoTrain = async () => {
    setTraining(true);
    try {
      const res = await voiceApi.runSttAutoTrain();
      toast.success(
        de
          ? `Auto-Training fertig: ${res.report.rules_added ?? 0} neue Regeln, ${res.report.samples_total ?? 0} Samples`
          : `Auto-train finished: ${res.report.rules_added ?? 0} rules added, ${res.report.samples_total ?? 0} samples`,
      );
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setTraining(false);
    }
  };

  const verifyBoost = async () => {
    setVerifying(true);
    try {
      const rep = await voiceApi.verifyAsrBoost(form.default_language || "de");
      setBoostReport(rep);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setVerifying(false);
    }
  };

  const addRule = async () => {
    if (!heard.trim() || !target.trim()) return;
    try {
      await voiceApi.addSttRule(heard.trim(), target.trim(), form.default_language || "de");
      setHeard("");
      setTarget("");
      toast.success(de ? "Korrekturregel & Tier-1-Boost gespeichert" : "Repair rule & Tier-1 boost saved");
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Card>
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <BrainCircuitIcon className="size-4 text-primary" />
              {msg.voiceTrainerTitle}
            </CardTitle>
            <CardDescription>{msg.voiceTrainerDesc}</CardDescription>
          </div>
          {trainer ? (
            <Badge variant="outline" className="mono text-[11px]">
              {trainer.rules_count} · {trainer.samples_count} samples · {Number(trainer.verified_audio_s || 0).toFixed(1)} s
            </Badge>
          ) : null}
        </div>
      </CardHeader>
      <CardContent className="flex flex-col gap-3 text-xs">
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <div
            data-checked={(form.auto_stt_repair ?? true) ? "true" : "false"}
            className="klar-toggle-card flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2"
          >
            <label htmlFor="voice-auto-stt-repair" className="cursor-pointer">
              {msg.voiceTrainerRepair}
            </label>
            <Switch
              id="voice-auto-stt-repair"
              checked={form.auto_stt_repair ?? true}
              onCheckedChange={(v) => setField("auto_stt_repair", v)}
            />
          </div>
          <div
            data-checked={(form.asr_boost_full_commands ?? true) ? "true" : "false"}
            className="klar-toggle-card flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2"
          >
            <label htmlFor="voice-asr-boost-full" className="cursor-pointer">
              {msg.voiceTrainerFullBoost}
            </label>
            <Switch
              id="voice-asr-boost-full"
              checked={form.asr_boost_full_commands ?? true}
              onCheckedChange={(v) => setField("asr_boost_full_commands", v)}
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" disabled={training} onClick={() => void triggerAutoTrain()}>
            <SparklesIcon className="size-3.5" />
            {training ? "…" : msg.voiceTrainerRun}
          </Button>
          <Button type="button" size="sm" variant="outline" disabled={verifying} onClick={() => void verifyBoost()}>
            <CheckCircle2Icon className="size-3.5" />
            {msg.voiceTrainerVerify}
          </Button>
          {trainer ? (
            <span className="mono text-[11px] text-muted-foreground">
              WER: {((Number.isFinite(trainer.avg_wer_before) ? trainer.avg_wer_before : 0) * 100).toFixed(1)}% →{" "}
              {((Number.isFinite(trainer.avg_wer_after) ? trainer.avg_wer_after : 0) * 100).toFixed(1)}% ·{" "}
              {trainer.total_repairs_applied} {de ? "Reparaturen" : "repairs"}
            </span>
          ) : null}
        </div>

        {boostReport ? (
          <div className="rounded-lg border border-border/60 bg-background/70 p-2.5 flex flex-col gap-1.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-semibold">
                {de ? "Verifizierter STT-Boost" : "Verified STT Boost"} ({boostReport.language})
              </span>
              <span className="mono text-[11px] text-emerald-300">
                {boostReport.estimated_tokens}/{boostReport.max_tokens} tokens · {boostReport.term_count} terms ·{" "}
                {boostReport.noise_leaks.length} noise leaks
              </span>
            </div>
            <p className="mono text-[11px] text-muted-foreground break-words m-0">{boostReport.prompt || "—"}</p>
          </div>
        ) : null}

        <div className="flex flex-wrap items-center gap-2">
          <Input
            className="flex-1 min-w-[140px]"
            placeholder={de ? "Verhört (z. B. Vorrang)" : "Misheard (e.g. Vorrang)"}
            value={heard}
            onChange={(e) => setHeard(e.target.value)}
          />
          <Input
            className="flex-1 min-w-[140px]"
            placeholder={de ? "Korrekt (z. B. Vorhang)" : "Target (e.g. Vorhang)"}
            value={target}
            onChange={(e) => setTarget(e.target.value)}
          />
          <Button type="button" size="sm" variant="outline" onClick={() => void addRule()}>
            <PlusIcon className="size-3.5" />
            {msg.voiceTrainerAddRule}
          </Button>
        </div>

        {trainer && trainer.rules.length > 0 ? (
          <div className="flex flex-wrap gap-1.5">
            {trainer.rules.slice(0, 16).map((r) => (
              <span
                key={`${r.heard}-${r.target}`}
                className="inline-flex items-center gap-1.5 rounded-full border border-border/70 bg-muted/20 px-2.5 py-0.5 text-[11px]"
              >
                <span className="text-muted-foreground line-through">{r.heard}</span>
                <span>→</span>
                <span className="font-medium text-foreground">{r.target}</span>
                <button
                  type="button"
                  aria-label="Delete rule"
                  className="text-muted-foreground hover:text-destructive"
                  onClick={() =>
                    void voiceApi
                      .deleteSttRule(r.heard)
                      .then(onRefresh)
                      .catch((err) => toast.error(err instanceof Error ? err.message : String(err)))
                  }
                >
                  <Trash2Icon className="size-3" />
                </button>
              </span>
            ))}
          </div>
        ) : null}
      </CardContent>
    </Card>
  );
}
