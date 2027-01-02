import { SparklesIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../api";
import type { Messages } from "../i18n";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";

export function PersonalityPrompt({
  t,
  personality,
  language,
}: {
  t: Messages;
  personality: string;
  language: string;
}) {
  const [flavor, setFlavor] = useState("");
  const [prompt, setPrompt] = useState("");
  useEffect(() => {
    let alive = true;
    api.llmVoice(personality, language)
      .then((next) => {
        if (!alive) return;
        setFlavor(next.flavor);
        setPrompt(next.prompt);
      })
      .catch(() => {
        if (!alive) return;
        setFlavor("");
        setPrompt("");
      });
    return () => {
      alive = false;
    };
  }, [personality, language]);
  if (!prompt) return null;
  return (
    <Field>
      <div className="klar-prompt-preview">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <FieldLabel className="inline-flex items-center gap-1.5 text-xs uppercase tracking-wider text-muted-foreground">
            <SparklesIcon className="size-3.5 text-primary" aria-hidden="true" />
            {t.personalityPrompt}
          </FieldLabel>
          <span className="chip mono text-[11px]">{personality} · {language}</span>
        </div>
        {flavor ? <p className="m-0 text-sm text-foreground/90 leading-snug">{flavor}</p> : null}
        <pre className="max-h-48 overflow-auto whitespace-pre-wrap rounded-lg border border-border/70 bg-background/80 p-3 font-mono text-xs leading-relaxed text-foreground/90">
          {prompt}
        </pre>
        <FieldDescription className="text-xs">{t.personalityPromptHint}</FieldDescription>
      </div>
    </Field>
  );
}
