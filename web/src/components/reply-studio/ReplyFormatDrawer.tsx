import { ChevronDownIcon, ChevronRightIcon, PenLineIcon, SaveIcon, SlidersHorizontalIcon, SparklesIcon } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import { api } from "../../api";
import type { Messages } from "../../i18n";
import { saveFailMessage, toastSaved, toastSaveFailed } from "../../saveToast";
import type { ConversationTurn, PolicyBundle, PolicyMatch, PolicyRule } from "../../types";
import { Drawer } from "../common";
import { SearchSelect, useHouseCatalog, withCurrent } from "../SearchSelect";
import { journalHeard } from "../WhyDrawer";
import { ReplyTemplateEditor } from "./ReplyTemplateEditor";
import { presetsForContext, replyStudioCopy } from "./replyStudioCopy";

type ScopeMode = "device" | "room" | "domain" | "intent";

function hasWhen(when: PolicyMatch): boolean {
  return Boolean(
    when.intent || when.domain || when.area || when.entity_id || when.floor || when.name || when.phrase || when.area_wide,
  );
}

function inferDomain(turn: ConversationTurn, entityId?: string): string {
  if (turn.domain) return turn.domain;
  const eid = entityId || turn.entity_ids?.[0] || "";
  if (eid.includes(".")) return eid.split(".", 1)[0] || "";
  return "";
}

function findMatchingFormatRule(
  policies: PolicyRule[],
  intent: string,
  domain: string,
  area: string,
  entityId: string,
): PolicyRule | null {
  for (const rule of policies) {
    if (rule.effect !== "format_reply") continue;
    const w = rule.when;
    if (w.intent && intent && w.intent.toLowerCase() !== intent.toLowerCase()) continue;
    if (w.domain && domain && w.domain.toLowerCase() !== domain.toLowerCase()) continue;
    if (w.entity_id && entityId && w.entity_id.toLowerCase() !== entityId.toLowerCase()) continue;
    if (w.area && area && w.area.toLowerCase() !== area.toLowerCase()) continue;
    if (w.intent || w.domain || w.entity_id || w.area) {
      return rule;
    }
  }
  return null;
}

function buildScopeWhen(
  scope: ScopeMode,
  base: { intent: string; domain: string; area: string; entityId: string },
): PolicyMatch {
  const intent = base.intent || undefined;
  switch (scope) {
    case "device":
      return { intent, entity_id: base.entityId || undefined, domain: base.domain || undefined };
    case "room":
      return { intent, domain: base.domain || undefined, area: base.area || undefined };
    case "domain":
      return { intent, domain: base.domain || undefined };
    case "intent":
      return { intent };
    default: {
      const _never: never = scope;
      return _never;
    }
  }
}

function defaultRuleLabel(de: boolean, intent: string, domain: string, area: string): string {
  const parts = [de ? "Antwort" : "Reply"];
  if (domain) parts.push(domain);
  else if (intent) parts.push(intent);
  if (area) parts.push(area);
  return parts.join(" · ").slice(0, 80);
}

export function ReplyFormatDrawer({
  turn,
  t,
  locale,
  onClose,
  onSaved,
}: {
  turn: ConversationTurn;
  t: Messages;
  locale: string;
  onClose: () => void;
  onSaved?: () => void;
}) {
  const copy = replyStudioCopy(locale);
  const heard = journalHeard(turn);
  const { entityOptions, rooms, domains, floors } = useHouseCatalog();

  const [bundle, setBundle] = useState<PolicyBundle | null>(null);
  const [intents, setIntents] = useState<string[]>([]);
  const [detecting, setDetecting] = useState(false);

  const [detectedIntent, setDetectedIntent] = useState(turn.intent || "");
  const [detectedEntityId, setDetectedEntityId] = useState(turn.entity_ids?.[0] || "");
  const [detectedDomain, setDetectedDomain] = useState(() => inferDomain(turn, turn.entity_ids?.[0]));
  const [detectedArea, setDetectedArea] = useState(turn.area || turn.preferred_area || "");

  const [editingRuleId, setEditingRuleId] = useState<string | null>(null);
  const [scope, setScope] = useState<ScopeMode>("domain");
  const [label, setLabel] = useState("");
  const [when, setWhen] = useState<PolicyMatch>({});
  const [template, setTemplate] = useState("");
  const [showFineTune, setShowFineTune] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  const intentOptions = useMemo(() => intents.map((name) => ({ value: name, label: name })), [intents]);

  // Load policies, intents, and auto-detect intent/slots for older journal turns lacking turn.intent
  useEffect(() => {
    let active = true;
    const init = async () => {
      setDetecting(true);
      try {
        const [loadedBundle, intentList] = await Promise.all([
          api.policies(),
          api.intents().catch(() => [] as string[]),
        ]);
        if (!active) return;
        setBundle(loadedBundle);
        setIntents(intentList);

        let intent = turn.intent || "";
        let entityId = turn.entity_ids?.[0] || "";
        let domain = inferDomain(turn, entityId);
        let area = turn.area || turn.preferred_area || "";

        if (!intent && heard) {
          const ev = await api
            .evaluatePolicies({ text: heard, language: copy.de ? "de" : "en" })
            .catch(() => null);
          if (!active) return;
          const first = ev?.outcome?.plan?.steps?.[0]?.intent;
          if (first) {
            intent = first.name || intent;
            const slotMap = Object.fromEntries(first.slots.map((s) => [s.name, s.value]));
            entityId = slotMap.entity_id || entityId;
            domain = slotMap.domain || (entityId.includes(".") ? entityId.split(".", 1)[0] : "") || domain;
            area = slotMap.area || slotMap.area_name || area;
          }
        }

        if (!active) return;
        setDetectedIntent(intent);
        setDetectedEntityId(entityId);
        setDetectedDomain(domain);
        setDetectedArea(area);

        const existing = findMatchingFormatRule(loadedBundle.policies, intent, domain, area, entityId);
        if (existing) {
          setEditingRuleId(existing.id);
          setLabel(existing.label || existing.id);
          setWhen({ ...existing.when });
          setTemplate(existing.payload || "");
          if (existing.when.entity_id) setScope("device");
          else if (existing.when.area) setScope("room");
          else if (existing.when.domain) setScope("domain");
          else setScope("intent");
        } else {
          const initialScope: ScopeMode = domain ? "domain" : entityId ? "device" : area ? "room" : "intent";
          setScope(initialScope);
          setWhen(buildScopeWhen(initialScope, { intent, domain, area, entityId }));
          setLabel(defaultRuleLabel(copy.de, intent, domain, initialScope === "room" ? area : ""));
          const firstPreset = presetsForContext(intent, domain)[0];
          setTemplate(firstPreset ? (copy.de ? firstPreset.templateDe : firstPreset.templateEn) : "{default}");
        }
      } catch (err) {
        if (active) setError(String(err));
      } finally {
        if (active) setDetecting(false);
      }
    };
    void init();
    return () => {
      active = false;
    };
  }, [turn, heard, copy.de]);

  const applyScope = (nextScope: ScopeMode) => {
    setScope(nextScope);
    const nextWhen = buildScopeWhen(nextScope, {
      intent: detectedIntent,
      domain: detectedDomain,
      area: detectedArea,
      entityId: detectedEntityId,
    });
    setWhen((prev) => ({ ...nextWhen, phrase: prev.phrase }));
    if (!editingRuleId) {
      setLabel(defaultRuleLabel(copy.de, detectedIntent, detectedDomain, nextScope === "room" ? detectedArea : ""));
    }
  };

  const switchToNewRule = () => {
    setEditingRuleId(null);
    const nextScope: ScopeMode = detectedDomain ? "domain" : detectedEntityId ? "device" : "intent";
    applyScope(nextScope);
    setLabel(defaultRuleLabel(copy.de, detectedIntent, detectedDomain, ""));
  };

  const updateWhenField = (key: keyof PolicyMatch, value: string) => {
    setWhen((prev) => ({ ...prev, [key]: value || undefined }));
  };

  const saveRule = async () => {
    setError("");
    if (!hasWhen(when)) {
      setError(copy.needMatcher);
      return;
    }
    if (!template.trim()) {
      setError(copy.needTemplate);
      return;
    }
    setSaving(true);
    try {
      const latest = await api.policies();
      const ruleId = editingRuleId || `reply-${Date.now().toString(36)}`;
      const rule: PolicyRule = {
        id: ruleId,
        enabled: true,
        label: (label.trim() || defaultRuleLabel(copy.de, when.intent || "", when.domain || "", when.area || "")).slice(0, 80),
        when,
        effect: "format_reply",
        payload: template.trim(),
      };
      const existsIdx = latest.policies.findIndex((item) => item.id === ruleId);
      const nextPolicies =
        existsIdx >= 0
          ? latest.policies.map((item, idx) => (idx === existsIdx ? rule : item))
          : [rule, ...latest.policies];
      await api.savePolicies({
        policies: nextPolicies,
        speech_bank: latest.speech_bank,
        match_controls: latest.match_controls ?? bundle?.match_controls ?? [],
      });
      toastSaved(t, copy.savedToast);
      onSaved?.();
      onClose();
    } catch (err) {
      toastSaveFailed(t, err);
      setError(saveFailMessage(t, err));
    } finally {
      setSaving(false);
    }
  };

  const scopePills: { key: ScopeMode; label: string; disabled: boolean }[] = [
    { key: "device", label: copy.scopeDevice, disabled: !detectedEntityId },
    { key: "room", label: copy.scopeRoom, disabled: !detectedArea },
    { key: "domain", label: copy.scopeDomain, disabled: !detectedDomain },
    { key: "intent", label: copy.scopeIntent, disabled: !detectedIntent },
  ];

  return (
    <Drawer title={copy.drawerTitle} onClose={onClose} closeLabel={t.close} wide>
      <div className="grid gap-4 pb-2">
        <p className="muted text-xs m-0">{copy.drawerSubtitle}</p>

        {/* Source conversation context */}
        <div className="rounded-lg border border-border bg-muted/25 p-3 grid gap-1.5 text-xs">
          {heard ? (
            <div>
              <span className="text-[10px] uppercase tracking-wider text-muted-foreground block">{copy.heardLabel}</span>
              <span className="font-medium text-foreground break-words">„{heard}“</span>
            </div>
          ) : null}
          {turn.speech ? (
            <div className="pt-1 border-t border-border/50">
              <span className="text-[10px] uppercase tracking-wider text-muted-foreground block">{copy.previousReply}</span>
              <span className="text-muted-foreground break-words">{turn.speech}</span>
            </div>
          ) : null}
          {editingRuleId ? (
            <div className="flex flex-wrap items-center justify-between gap-2 pt-1.5 border-t border-border/50">
              <span className="chip intent inline-flex items-center gap-1 text-[11px]">
                <PenLineIcon className="size-3" aria-hidden="true" />
                {copy.existingRuleBadge}
              </span>
              <button type="button" className="klar-mini-btn" onClick={switchToNewRule}>
                {copy.newRuleBtn}
              </button>
            </div>
          ) : null}
        </div>

        {detecting ? <p className="muted text-xs m-0">{copy.detecting}</p> : null}

        {/* Step 1: Rule / Matcher */}
        <section className="klar-rail-stage grid gap-3">
          <div>
            <div className="flex items-center gap-2 mb-0.5">
              <span className="klar-step-badge">1</span>
              <span className="klar-kicker">{copy.stepMatcher}</span>
            </div>
            <p className="muted text-xs m-0">{copy.stepMatcherHint}</p>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {scopePills.map((pill) => (
              <button
                key={pill.key}
                type="button"
                disabled={pill.disabled}
                className={`chip${scope === pill.key ? " on" : ""}`}
                onClick={() => applyScope(pill.key)}
              >
                {pill.label}
              </button>
            ))}
          </div>

          {/* Active matcher summary pills */}
          <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
            {when.intent ? <span className="chip mono">intent: {when.intent}</span> : null}
            {when.domain ? <span className="chip mono">domain: {when.domain}</span> : null}
            {when.area ? <span className="chip mono">area: {when.area}</span> : null}
            {when.entity_id ? <span className="chip mono">entity: {when.entity_id}</span> : null}
            {when.floor ? <span className="chip mono">floor: {when.floor}</span> : null}
            {when.phrase ? <span className="chip mono">phrase: {when.phrase}</span> : null}
          </div>

          <div>
            <button
              type="button"
              className="klar-mini-btn"
              onClick={() => setShowFineTune((v) => !v)}
            >
              {showFineTune ? <ChevronDownIcon className="size-3.5" /> : <ChevronRightIcon className="size-3.5" />}
              <SlidersHorizontalIcon className="size-3.5" />
              {copy.fineTune}
            </button>
          </div>

          {showFineTune ? (
            <div className="klar-house-form-grid pt-1">
              <div>
                <label htmlFor="klar-rs-label">{copy.ruleName}</label>
                <input id="klar-rs-label" value={label} onChange={(ev) => setLabel(ev.target.value)} maxLength={80} />
              </div>
              <div>
                <label htmlFor="klar-rs-intent">{t.whenIntent}</label>
                <SearchSelect
                  id="klar-rs-intent"
                  value={when.intent || ""}
                  options={withCurrent(intentOptions, when.intent || "")}
                  onChange={(value) => updateWhenField("intent", value)}
                  placeholder={t.whenIntent}
                />
              </div>
              <div>
                <label htmlFor="klar-rs-domain">{t.whenDomain}</label>
                <SearchSelect
                  id="klar-rs-domain"
                  value={when.domain || ""}
                  options={withCurrent(domains, when.domain || "")}
                  onChange={(value) => updateWhenField("domain", value)}
                  placeholder={t.whenDomain}
                />
              </div>
              <div>
                <label htmlFor="klar-rs-area">{t.whenArea}</label>
                <SearchSelect
                  id="klar-rs-area"
                  value={when.area || ""}
                  options={withCurrent(rooms, when.area || "")}
                  onChange={(value) => updateWhenField("area", value)}
                  placeholder={t.whenArea}
                />
              </div>
              <div>
                <label htmlFor="klar-rs-entity">{t.whenEntity}</label>
                <SearchSelect
                  id="klar-rs-entity"
                  value={when.entity_id || ""}
                  options={withCurrent(entityOptions, when.entity_id || "")}
                  onChange={(value) => updateWhenField("entity_id", value)}
                  placeholder={t.whenEntity}
                />
              </div>
              <div>
                <label htmlFor="klar-rs-floor">{t.whenFloor}</label>
                <SearchSelect
                  id="klar-rs-floor"
                  value={when.floor || ""}
                  options={withCurrent(floors, when.floor || "")}
                  onChange={(value) => updateWhenField("floor", value)}
                  placeholder={t.whenFloor}
                />
              </div>
              <div className="sm:col-span-2">
                <label htmlFor="klar-rs-phrase">{t.whenPhrase}</label>
                <input
                  id="klar-rs-phrase"
                  placeholder={t.whenPhrase}
                  value={when.phrase || ""}
                  onChange={(ev) => updateWhenField("phrase", ev.target.value)}
                />
              </div>
            </div>
          ) : null}
        </section>

        {/* Step 2: Action (Post-Execute) */}
        <section className="rounded-lg border border-border bg-card p-3 flex items-start gap-2.5">
          <span className="klar-step-badge shrink-0">2</span>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="klar-kicker">{copy.stepAction}</span>
              <span className="chip intent inline-flex items-center gap-1 text-[11px]">
                <SparklesIcon className="size-3" aria-hidden="true" />
                {copy.actionTitle}
              </span>
            </div>
            <p className="muted text-xs m-0 mt-1">{copy.actionDesc}</p>
          </div>
        </section>

        {/* Step 3: Schema / Template + Live Preview */}
        <section className="klar-rail-stage grid gap-3">
          <div>
            <div className="flex items-center gap-2 mb-0.5">
              <span className="klar-step-badge">3</span>
              <span className="klar-kicker">{copy.stepSchema}</span>
            </div>
            <p className="muted text-xs m-0">{copy.stepSchemaHint}</p>
          </div>
          <ReplyTemplateEditor
            locale={locale}
            template={template}
            onChange={setTemplate}
            fallbackBefore={turn.speech}
            context={{
              intent: when.intent || detectedIntent || "HassGetState",
              domain: when.domain || detectedDomain || undefined,
              entity_id: when.entity_id || detectedEntityId || undefined,
              area: when.area || detectedArea || undefined,
              floor: when.floor || undefined,
              language: copy.de ? "de" : "en",
              speaker: turn.speaker_name || undefined,
              utterance: heard || undefined,
            }}
          />
        </section>

        {error ? (
          <p className="danger text-xs m-0" role="alert">
            {error}
          </p>
        ) : null}

        <div className="flex flex-wrap items-center justify-end gap-2 pt-2 border-t border-border">
          <Button variant="ghost" size="sm" type="button" onClick={onClose} disabled={saving}>
            {t.cancel}
          </Button>
          <Button variant="default" size="sm" type="button" onClick={() => void saveRule()} disabled={saving || detecting}>
            <SaveIcon className="size-3.5" />
            {saving ? copy.saving : copy.savePermanent}
          </Button>
        </div>
      </div>
    </Drawer>
  );
}
