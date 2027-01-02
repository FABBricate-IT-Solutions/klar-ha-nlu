import { CpuIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { toast } from "sonner";
import { api } from "../api";
import type { Messages } from "../i18n";
import { toastSaved, toastSaveFailed } from "../saveToast";
import { useLlmForm } from "../useLlmForm";
import { LlmProviderFields } from "./LlmProviderFields";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";

const VoiceLlmStudio = lazy(async () => {
  const mod = await import("./llm/VoiceLlmStudio");
  return { default: mod.VoiceLlmStudio };
});

const LocalRustLlmCard = lazy(async () => {
  const mod = await import("./llm/LocalRustLlmCard");
  return { default: mod.LocalRustLlmCard };
});

export function LlmSettingsCard({ t, locale }: { t: Messages; locale?: string }) {
  const de = (locale || "").toLowerCase().startsWith("de");
  const form = useLlmForm();
  const { load: fill, saved: endpoint } = form;
  const [busy, setBusy] = useState(false);
  // False until the stored endpoint was read; the empty fields are placeholders until then.
  const [loaded, setLoaded] = useState(false);
  const [showLocalStudio, setShowLocalStudio] = useState(false);

  useEffect(() => {
    api.llmEndpoint().then((next) => {
      setLoaded(true);
      fill(next);
    }).catch((err) => {
      const text = err instanceof Error ? err.message : "";
      toast.error(text.startsWith("401") ? t.saveUnauthorized : t.trainerFail);
    });
  }, [fill, t.saveUnauthorized, t.trainerFail]);

  const save = async () => {
    if (!loaded || form.keyMissing) return;
    setBusy(true);
    try {
      const next = await api.saveLlmEndpoint(form.payload());
      fill(next);
      toastSaved(t, [next.model, next.base_url].filter(Boolean).join(" · "));
    } catch (err) {
      toastSaveFailed(t, err);
    } finally {
      setBusy(false);
    }
  };

  const clear = async () => {
    setBusy(true);
    try {
      fill(await api.saveLlmEndpoint({ configured: false }));
      toastSaved(t, t.llmNotConfigured);
    } catch (err) {
      toastSaveFailed(t, err);
    } finally {
      setBusy(false);
    }
  };

  const localOpen = showLocalStudio || form.provider === "local" || endpoint.provider === "local";

  return (
    <div className="flex min-w-0 flex-col gap-4">
      {localOpen ? (
        <Suspense fallback={null}>
          <LocalRustLlmCard form={form} locale={locale} />
        </Suspense>
      ) : (
        <Card className="klar-surface-card border-primary/25 bg-gradient-to-r from-primary/6 via-background to-cyan-500/5">
          <CardHeader className="py-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <CardTitle className="flex items-center gap-2 text-sm">
                  <CpuIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
                  {de ? "Eingebaute Klar Rust LLM Engine (CPU · GPU · NPU · Hybrid)" : "Built-in Klar Rust LLM Engine (CPU · GPU · NPU · Hybrid)"}
                </CardTitle>
                <CardDescription className="text-xs mt-0.5">
                  {de
                    ? "Kleine, ultraschnelle lokale Modelle (Qwen3 0.6B, Qwen2.5 0.5B, SmolLM2 360M) direkt in Klar laden — ohne Ollama oder Cloud."
                    : "Download compact, ultra-fast local models (Qwen3 0.6B, Qwen2.5 0.5B, SmolLM2 360M) directly inside Klar — zero Ollama or cloud."}
                </CardDescription>
              </div>
              <Button type="button" size="sm" variant="outline" onClick={() => setShowLocalStudio(true)}>
                {de ? "Lokale Modelle öffnen" : "Open local models"}
              </Button>
            </div>
          </CardHeader>
        </Card>
      )}
      <Suspense fallback={null}>
        <VoiceLlmStudio form={form} locale={locale} />
      </Suspense>
      <Card className="klar-surface-card">
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <CpuIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
              {t.llm}
            </CardTitle>
            <Badge
              variant="outline"
              className={
                endpoint.configured
                  ? "gap-1.5 border-emerald-500/40 bg-emerald-500/10 text-emerald-400"
                  : "text-muted-foreground"
              }
            >
              <span className={`size-1.5 rounded-full ${endpoint.configured ? "bg-emerald-500" : "bg-muted-foreground"}`} />
              {endpoint.configured ? t.llmConfigured : t.llmNotConfigured}
            </Badge>
          </div>
          <CardDescription>{t.llmHint}</CardDescription>
          {endpoint.configured ? (
            <p className="font-mono text-xs text-muted-foreground m-0 rounded-lg border border-border/70 bg-muted/20 px-2.5 py-1.5 w-fit">
              {endpoint.model} · {endpoint.base_url}
              {endpoint.source ? ` · ${t.source}: ${endpoint.source}` : null}
            </p>
          ) : null}
        </CardHeader>
        <CardContent>
          <LlmProviderFields t={t} form={form} />
        </CardContent>
        <CardFooter className="flex flex-wrap gap-2">
          <Button type="button" disabled={busy || !loaded || form.keyMissing} onClick={() => void save()}>{t.save}</Button>
          <Button type="button" variant="ghost" disabled={busy || !endpoint.configured} onClick={() => void clear()}>{t.llmClear}</Button>
        </CardFooter>
      </Card>
    </div>
  );
}
