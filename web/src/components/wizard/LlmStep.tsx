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
  const connected = Boolean(form.saved.configured || form.baseUrl.trim());
  return (
    <FieldGroup className="gap-3">
      <LlmPipelinePreview connected={connected} modelName={form.model.trim() || undefined} locale={locale} />
      <p>{copy.missLead}</p>
      <LlmProviderFields t={chrome} form={form} idPrefix="wizard-" modelInputId="wizard-llm-model" />
      <p className="caption">{copy.llmSkip}</p>
      <p className="caption" style={{ color: "var(--danger)" }}>{copy.missWarn}</p>
    </FieldGroup>
  );
}
