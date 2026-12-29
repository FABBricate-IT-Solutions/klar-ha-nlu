import { ArrowUpRightIcon, FlaskConicalIcon } from "lucide-react";
import { Kpi } from "../common";
import { DecisionBadge } from "../DecisionBadge";
import { Guide } from "../Guide";
import { PolicyPath } from "../PolicyPath";
import type { Messages } from "../../i18n";
import type { PolicyTrace } from "../../types";
import { lotseCopy } from "./lotseCopy";
import {
  asRows,
  asStrings,
  Chips,
  Flag,
  flagOn,
  GapRows,
  HealthView,
  MatcherRows,
  openEntity,
  openLabWith,
  Panel,
  Rows,
  textOf,
  type LotseViewActions,
} from "./LotseViewCards";

export type { LotseViewActions } from "./LotseViewCards";

export type LotseViewKind =
  | "guide"
  | "architecture"
  | "health"
  | "path"
  | "gaps"
  | "entity"
  | "house"
  | "matchers"
  | "policies"
  | "lexicon"
  | "areas"
  | "floors"
  | "engine"
  | "counts"
  | "validate"
  | "write"
  | "languages"
  | "phrases"
  | "turns"
  | "seeds"
  | "speech";

export type LotseViewSpec = {
  kind: LotseViewKind;
  payload: Record<string, unknown>;
};

function asTrace(value: unknown): PolicyTrace | null {
  return value && typeof value === "object" ? (value as PolicyTrace) : null;
}

export function inferLotseView(name: string): LotseViewKind {
  switch (name) {
    case "get_health":
      return "health";
    case "list_gaps":
      return "gaps";
    case "list_matchers":
      return "matchers";
    case "list_policies":
      return "policies";
    case "list_seeds":
      return "seeds";
    case "list_speech":
      return "speech";
    case "list_languages":
      return "languages";
    case "list_lexicon_paths":
    case "get_lexicon":
      return "lexicon";
    case "search_house":
      return "house";
    case "get_entity":
      return "entity";
    case "validate_proposal":
      return "validate";
    case "explain_klar":
      return "architecture";
    case "try_sentence":
      return "path";
    case "list_areas":
      return "areas";
    case "list_floors":
      return "floors";
    case "count_house":
      return "counts";
    case "list_engine":
      return "engine";
    case "list_phrases":
      return "phrases";
    case "list_turns":
      return "turns";
    case "apply_lexicon":
    case "apply_phrases":
    case "apply_match":
    case "apply_house":
    case "apply_aliases":
    case "apply_entity":
    case "apply_area":
    case "apply_speech":
    case "apply_engine":
    case "apply_ui":
      return "write";
    default:
      return "guide";
  }
}

export function parseLotseViewKind(raw: string): LotseViewKind | null {
  switch (raw) {
    case "guide":
    case "architecture":
    case "health":
    case "path":
    case "gaps":
    case "entity":
    case "house":
    case "matchers":
    case "policies":
    case "lexicon":
    case "areas":
    case "floors":
    case "engine":
    case "counts":
    case "validate":
    case "write":
    case "languages":
    case "phrases":
    case "turns":
    case "seeds":
    case "speech":
      return raw;
    default:
      return null;
  }
}

export function LotseView({
  spec,
  t,
  actions,
  embedded = false,
}: {
  spec: LotseViewSpec;
  t: Messages;
  actions?: LotseViewActions;
  embedded?: boolean;
}) {
  const { kind, payload } = spec;
  const copy = lotseCopy(actions?.locale);

  switch (kind) {
    case "health":
      return <HealthView payload={payload} t={t} locale={actions?.locale} hideTitle={embedded} />;
    case "guide":
    case "architecture":
      return (
        <Guide
          title={textOf(payload, "title") || t.trainer}
          steps={asRows(payload.steps).map((row, index) => ({
            id: textOf(row, "id") || String(index),
            label: textOf(row, "label"),
            hint: textOf(row, "hint"),
          }))}
        />
      );
    case "path": {
      const sentence = textOf(payload, "text");
      const decision = textOf(payload, "decision");
      return (
        <Panel
          title={sentence || textOf(payload, "speech") || t.speech}
          right={
            <div className="flex items-center gap-1.5">
              {decision ? <DecisionBadge decision={decision} /> : null}
              {sentence ? (
                <button type="button" className="lotse-row-link" title={copy.openInLab} onClick={() => openLabWith(sentence)}>
                  <FlaskConicalIcon className="size-3.5" />
                </button>
              ) : null}
            </div>
          }
        >
          {textOf(payload, "speech") ? <p className="text-sm">{textOf(payload, "speech")}</p> : null}
          <PolicyPath t={t} trace={asTrace(payload.policy_trace)} />
        </Panel>
      );
    }
    case "gaps":
      return (
        <Panel title={t.coverageOpen}>
          <GapRows
            rows={asRows(payload.gaps)}
            total={Number(payload.total ?? asRows(payload.gaps).length)}
            missingArea={Number(payload.missing_area_count ?? 0)}
            weakName={Number(payload.weak_name_count ?? 0)}
            t={t}
            actions={actions}
          />
        </Panel>
      );
    case "entity": {
      const id = textOf(payload, "entity_id");
      const domain = textOf(payload, "domain");
      const liveState = textOf(payload, "state");
      const attrs = payload.attributes && typeof payload.attributes === "object" && !Array.isArray(payload.attributes)
        ? (payload.attributes as Record<string, unknown>)
        : null;
      const liveBadges: string[] = [];
      if (liveState) liveBadges.push(liveState);
      if (attrs) {
        if (attrs.current_temperature != null) liveBadges.push(`${attrs.current_temperature} °C`);
        if (attrs.temperature != null) liveBadges.push(`→ ${attrs.temperature} °C`);
        if (typeof attrs.brightness === "number") liveBadges.push(`${Math.round((attrs.brightness / 255) * 100)}%`);
        if (attrs.unit_of_measurement && attrs.current_temperature == null && attrs.temperature == null && liveBadges.length === 1) {
          liveBadges[0] = `${liveState} ${attrs.unit_of_measurement}`;
        }
      }
      return (
        <Panel
          title={textOf(payload, "name") || t.entities}
          right={
            id ? (
              <button type="button" className="lotse-row-link" title={copy.inspectEntity} onClick={() => openEntity(id)}>
                <ArrowUpRightIcon className="size-3.5" />
              </button>
            ) : null
          }
        >
          {id ? <p className="mono text-xs text-muted-foreground">{id}</p> : null}
          <div className="flex flex-wrap gap-1.5">
            {liveBadges.length > 0 ? <span className="chip on">{liveBadges.join(" · ")}</span> : null}
            {textOf(payload, "area") ? <span className="chip">{textOf(payload, "area")}</span> : <span className="chip">{t.unmapped}</span>}
            {textOf(payload, "suggested_name") ? <span className="chip on">{textOf(payload, "suggested_name")}</span> : null}
            <Flag on={flagOn(payload.exposed)} label={t.assistVisible} />
            {domain === "light" || flagOn(payload.preferred) ? <Flag on={flagOn(payload.preferred)} label={t.preferred} /> : null}
            {flagOn(payload.nlu_ignore) ? <Flag on label={t.nluIgnore} /> : null}
          </div>
          {asStrings(payload.tags).length > 0 ? <Chips items={asStrings(payload.tags)} /> : null}
          {asStrings(payload.aliases).length > 0 ? <Chips items={asStrings(payload.aliases)} hot /> : null}
        </Panel>
      );
    }
    case "house":
      return (
        <Panel title={t.house}>
          {asRows(payload.entities).length > 0 ? <Rows rows={asRows(payload.entities)} primary="name" secondary="entity_id" linkEntityKey="entity_id" /> : null}
          {asRows(payload.areas).length > 0 ? <Rows rows={asRows(payload.areas)} primary="name" secondary="area_id" /> : null}
          {asRows(payload.floors).length > 0 ? <Rows rows={asRows(payload.floors)} primary="name" secondary="floor_id" /> : null}
          {asRows(payload.entities).length === 0 && asRows(payload.areas).length === 0 && asRows(payload.floors).length === 0 ? <p className="muted">—</p> : null}
        </Panel>
      );
    case "matchers":
      return <Panel title={t.pathMatch}><MatcherRows rows={asRows(payload.matchers)} /></Panel>;
    case "policies":
      return <Panel title={t.pathHouse}><Rows rows={asRows(payload.policies)} primary="label" secondary="id" /></Panel>;
    case "lexicon":
      return (
        <Panel title={textOf(payload, "path") || t.lexiconOverlay}>
          {textOf(payload, "path") ? <p className="mono text-xs">{textOf(payload, "path")}</p> : null}
          <Chips items={asStrings(payload.paths)} />
        </Panel>
      );
    case "areas":
      return <Panel title={t.rooms}><Rows rows={asRows(payload.areas)} primary="name" secondary="area_id" /></Panel>;
    case "floors":
      return <Panel title={t.floors}><Rows rows={asRows(payload.floors)} primary="name" secondary="floor_id" /></Panel>;
    case "engine":
      return (
        <Panel title={t.engineReady}>
          <Chips items={asStrings(payload.languages)} hot />
          <div className="flex flex-wrap gap-1.5">
            {textOf(payload, "llm_model") ? (
              <span className="chip on">
                LLM: {textOf(payload, "llm_model")}
                {textOf(payload, "llm_provider") ? ` (${textOf(payload, "llm_provider")})` : ""}
              </span>
            ) : null}
            {textOf(payload, "personality") ? <span className="chip">{textOf(payload, "personality")}</span> : null}
            {textOf(payload, "mode") ? <span className="chip">{textOf(payload, "mode")}</span> : null}
            <Flag on={flagOn(payload.refine_speech)} label={t.refineSpeech} />
            <Flag on={flagOn(payload.nlu_rag)} label={t.nluRag} />
            <Flag on={flagOn(payload.calendar_llm)} label={t.calendarLlm} />
            <Flag on={flagOn(payload.web_lookup)} label={t.webLookup} />
            <Flag on={flagOn(payload.news_briefing)} label={t.newsBriefing} />
            <Flag on={flagOn(payload.quiet_ack)} label={t.quietAck} />
            {textOf(payload, "theme") === "light" ? <span className="chip">{t.appearanceLight}</span> : <span className="chip">{t.appearanceDark}</span>}
          </div>
        </Panel>
      );
    case "counts":
      return (
        <div className="grid grid-cols-2 gap-2">
          <Kpi value={textOf(payload, "leftover") || "0"} label={t.coverageOpen} hot={Number(textOf(payload, "leftover") || "0") > 0} />
          <Kpi value={textOf(payload, "entities") || "0"} label={t.houseDevices} />
          {payload.assist_exposed != null ? (
            <Kpi value={textOf(payload, "assist_exposed")} label={t.assistVisible} />
          ) : null}
          <Kpi value={textOf(payload, "areas") || "0"} label={t.rooms} />
          <Kpi value={textOf(payload, "floors") || "0"} label={t.floors} />
        </div>
      );
    case "validate":
      return (
        <Panel title={payload.ok === false ? t.trainerFail : t.trainerOk}>
          <Rows rows={asRows(payload.errors)} primary="message" secondary="path" />
          <Rows rows={asRows(payload.warnings)} primary="message" secondary="path" />
        </Panel>
      );
    case "write":
      return (
        <Panel title={payload.ok === false ? t.trainerFail : t.trainerOk}>
          {textOf(payload, "entity_id") ? <p className="mono text-xs">{textOf(payload, "entity_id")}</p> : null}
          {asRows(payload.assigned).length > 0 ? <Rows rows={asRows(payload.assigned)} primary="entity_id" secondary="area" linkEntityKey="entity_id" /> : null}
          {asStrings(payload.aliases).length > 0 ? <Chips items={asStrings(payload.aliases)} hot /> : null}
          {asStrings(payload.remove_aliases).length > 0 ? <Chips items={asStrings(payload.remove_aliases)} /> : null}
          {asStrings(payload.removed).length > 0 ? <Chips items={asStrings(payload.removed)} /> : null}
          {textOf(payload, "rule_id") ? <span className="chip on">{textOf(payload, "rule_id")}</span> : null}
          {textOf(payload, "error") ? <p className="text-xs text-destructive">{textOf(payload, "error")}</p> : null}
        </Panel>
      );
    case "languages":
      return <Panel title={t.languages}><Chips items={asStrings(payload.languages)} hot /></Panel>;
    case "phrases":
      return <Panel title={t.custom}><Rows rows={asRows(payload.phrases)} primary="phrase" secondary="intent" /></Panel>;
    case "turns": {
      const turns = asRows(payload.turns);
      const totalMatched = Number(payload.total_matched ?? turns.length);
      if (turns.length === 0) return <Panel title={t.conversations}><p className="muted">—</p></Panel>;
      return (
        <Panel
          title={t.conversations}
          right={totalMatched > turns.length ? <span className="caption">{turns.length} / {totalMatched}</span> : null}
        >
          <ul className="trainer-card-list">
            {turns.slice(0, 12).map((row, index) => {
              const when = textOf(row, "when").slice(11, 19);
              const primary = textOf(row, "text") || textOf(row, "utterance") || textOf(row, "label") || "—";
              return (
                <li className="list-row" key={`${textOf(row, "ts_ms") || textOf(row, "id") || index}`}>
                  <span className="min-w-0 truncate">
                    {when ? <code className="mono text-xs text-muted-foreground mr-1.5">{when}</code> : null}
                    {primary}
                  </span>
                  <DecisionBadge decision={textOf(row, "decision")} />
                </li>
              );
            })}
          </ul>
        </Panel>
      );
    }
    case "seeds":
      return <Panel title={t.pathHouse}><MatcherRows rows={asRows(payload.seeds)} /></Panel>;
    case "speech":
      return <Panel title={t.speech}><Rows rows={asRows(payload.entries)} primary="rule_id" /></Panel>;
    default: {
      const _never: never = kind;
      return _never;
    }
  }
}
