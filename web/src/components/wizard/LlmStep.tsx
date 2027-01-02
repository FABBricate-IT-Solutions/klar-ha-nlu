import { LocalRustLlmCard } from "../llm/LocalRustLlmCard";
import { LlmProviderFields } from "../LlmProviderFields";
import { LlmPipelinePreview } from "./WizardVisuals";
import type { Messages } from "../../i18n";
import type { WizardMessages } from "../../i18n/wizard";
import type { LlmForm } from "../../useLlmForm";
import { FieldGroup } from "@/components/ui/field";

export function LlmStep({
  copy,
  chrome,
  form,
  locale = "de",
}: {
  copy: WizardMessages;
  chrome: Messages;
  form: LlmForm;
  locale?: string;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const connected = Boolean(form.saved.configured || form.baseUrl.trim());
  return (
    <FieldGroup className="gap-3">
      <LlmPipelinePreview connected={connected} modelName={form.model.trim() || undefined} locale={locale} />
      <p className="m-0 text-sm text-muted-foreground">{copy.missLead}</p>
      <LocalRustLlmCard form={form} locale={locale} compact />
      <details className="rounded-xl border border-border/60 bg-muted/10 px-3.5 py-2.5" open={form.provider !== "local"}>
        <summary className="cursor-pointer text-xs font-semibold text-foreground select-none">
          {de ? "Externes LLM verbinden (Ollama, Lemonade, OpenAI, Gemini, Claude…)" : "Connect external LLM (Ollama, Lemonade, OpenAI, Gemini, Claude…)"}
        </summary>
        <div className="pt-3">
          <LlmProviderFields t={chrome} form={form} idPrefix="wizard-" modelInputId="wizard-llm-model" />
        </div>
      </details>
      <p className="caption">{copy.llmSkip}</p>
      <p className="caption" style={{ color: "var(--danger)" }}>{copy.missWarn}</p>
    </FieldGroup>
  );
}
