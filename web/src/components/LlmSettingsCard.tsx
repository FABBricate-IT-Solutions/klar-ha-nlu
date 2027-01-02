import { CloudIcon, CpuIcon, SparklesIcon } from "lucide-react";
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
  const [llmTab, setLlmTab] = useState<"provider" | "local" | "presets" | null>(null);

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

  const defaultTab: "provider" | "local" = form.provider === "local" || endpoint.provider === "local" ? "local" : "provider";
  const activeTab = llmTab ?? defaultTab;

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="klar-segmented" role="tablist" aria-label={t.llm}>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "provider"}
            className={activeTab === "provider" ? "is-active" : ""}
            onClick={() => setLlmTab("provider")}
          >
            <CloudIcon className="size-3.5" />
            {de ? "Anbieter & Endpunkt" : "Provider & Endpoint"}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "local"}
            className={activeTab === "local" ? "is-active" : ""}
            onClick={() => setLlmTab("local")}
          >
            <CpuIcon className="size-3.5" />
            {de ? "Eingebautes Rust LLM" : "Built-in Rust LLM"}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "presets"}
            className={activeTab === "presets" ? "is-active" : ""}
            onClick={() => setLlmTab("presets")}
          >
            <SparklesIcon className="size-3.5" />
            {de ? "Schnell-Presets & Test" : "Fast Presets & Probe"}
          </button>
        </div>
        <Badge
          variant="outline"
          className={
            endpoint.configured
              ? "gap-1.5 border-emerald-500/40 bg-emerald-500/10 text-emerald-400"
              : "text-muted-foreground"
          }
        >
          <span className={`size-1.5 rounded-full ${endpoint.configured ? "bg-emerald-500" : "bg-muted-foreground"}`} />
          {endpoint.configured ? `${endpoint.model || t.llmConfigured}` : t.llmNotConfigured}
        </Badge>
      </div>

      {activeTab === "local" ? (
        <Suspense fallback={null}>
          <LocalRustLlmCard form={form} locale={locale} />
        </Suspense>
      ) : null}

      {activeTab === "presets" ? (
        <Suspense fallback={null}>
          <VoiceLlmStudio form={form} locale={locale} />
        </Suspense>
      ) : null}

      {activeTab === "provider" ? (
        <div className="flex min-w-0 flex-col gap-4">
          <Card className="klar-surface-card">
            <CardHeader className="pb-3">
              <CardTitle className="flex items-center gap-2 text-base">
                <CpuIcon className="size-4 text-primary shrink-0" aria-hidden="true" />
                {t.llm}
              </CardTitle>
              <CardDescription>{t.llmHint}</CardDescription>
              {endpoint.configured ? (
                <p className="font-mono text-xs text-muted-foreground m-0 rounded-lg border border-border/70 bg-muted/20 px-2.5 py-1.5 w-fit">
                  {endpoint.model} · {endpoint.base_url}
                  {endpoint.source ? ` · ${t.source}: ${endpoint.source}` : null}
                </p>
              ) : null}
            </CardHeader>
            <CardContent>
              <LlmProviderFields t={t} form={form} locale={locale} />
            </CardContent>
            <CardFooter className="flex flex-wrap gap-2">
              <Button type="button" disabled={busy || !loaded || form.keyMissing} onClick={() => void save()}>{t.save}</Button>
              <Button type="button" variant="ghost" disabled={busy || !endpoint.configured} onClick={() => void clear()}>{t.llmClear}</Button>
            </CardFooter>
          </Card>
          <Suspense fallback={null}>
            <VoiceLlmStudio form={form} locale={locale} />
          </Suspense>
        </div>
      ) : null}
    </div>
  );
}
