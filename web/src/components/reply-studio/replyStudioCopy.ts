export type PlaceholderGroup = "place" | "values" | "context";
export type PlaceholderKind = "literal" | "home" | "value" | "context";

export type ReplyPlaceholderDef = {
  key: string;
  token: string;
  group: PlaceholderGroup;
  kind: Exclude<PlaceholderKind, "literal">;
  labelDe: string;
  labelEn: string;
  hintDe: string;
  hintEn: string;
};

export const REPLY_PLACEHOLDERS: ReplyPlaceholderDef[] = [
  {
    key: "area",
    token: "{area}",
    group: "place",
    kind: "home",
    labelDe: "Raum",
    labelEn: "Room",
    hintDe: "Raumname, z. B. Wohnzimmer",
    hintEn: "Room name, e.g. Living Room",
  },
  {
    key: "name",
    token: "{name}",
    group: "place",
    kind: "home",
    labelDe: "Gerät",
    labelEn: "Device",
    hintDe: "Gerätename, z. B. Heizung Wohnzimmer",
    hintEn: "Device friendly name",
  },
  {
    key: "target",
    token: "{target}",
    group: "place",
    kind: "home",
    labelDe: "Ziel",
    labelEn: "Target",
    hintDe: "Natürliche Zielbezeichnung von Klar",
    hintEn: "Natural spoken target phrase",
  },
  {
    key: "floor",
    token: "{floor}",
    group: "place",
    kind: "home",
    labelDe: "Etage",
    labelEn: "Floor",
    hintDe: "Stockwerk / Etage, falls genannt",
    hintEn: "Floor name if present",
  },
  {
    key: "setpoint",
    token: "{setpoint}",
    group: "values",
    kind: "value",
    labelDe: "Sollwert",
    labelEn: "Setpoint",
    hintDe: "Eingestellte Zieltemperatur (z. B. 24)",
    hintEn: "Target climate temperature",
  },
  {
    key: "current_temp",
    token: "{current_temp}",
    group: "values",
    kind: "value",
    labelDe: "Ist-Temp.",
    labelEn: "Current temp",
    hintDe: "Aktuell gemessene Temperatur (z. B. 21,6)",
    hintEn: "Measured temperature reading",
  },
  {
    key: "value",
    token: "{value}",
    group: "values",
    kind: "value",
    labelDe: "Wert",
    labelEn: "Value",
    hintDe: "Hauptwert des Intents (Temperatur, Helligkeit, Position)",
    hintEn: "Primary numeric value for the intent",
  },
  {
    key: "unit",
    token: "{unit}",
    group: "values",
    kind: "value",
    labelDe: "Einheit",
    labelEn: "Unit",
    hintDe: "Explizite Einheit, z. B. Grad Celsius / Grad Fahrenheit",
    hintEn: "Explicit unit, e.g. degrees Celsius / Fahrenheit",
  },
  {
    key: "unit_short",
    token: "{unit_short}",
    group: "values",
    kind: "value",
    labelDe: "Einheit kurz",
    labelEn: "Short unit",
    hintDe: "Kurze Einheit, z. B. Grad / degrees",
    hintEn: "Short degree word, e.g. degrees",
  },
  {
    key: "state",
    token: "{state}",
    group: "values",
    kind: "value",
    labelDe: "Zustand",
    labelEn: "State",
    hintDe: "Gesprochener Zustand (an, aus, heizt, offen)",
    hintEn: "Spoken state word (on, off, heating, open)",
  },
  {
    key: "brightness",
    token: "{brightness}",
    group: "values",
    kind: "value",
    labelDe: "Helligkeit",
    labelEn: "Brightness",
    hintDe: "Prozentwert bei Licht/Lüfter",
    hintEn: "Brightness or speed percentage",
  },
  {
    key: "color",
    token: "{color}",
    group: "values",
    kind: "value",
    labelDe: "Farbe",
    labelEn: "Color",
    hintDe: "Lichtfarbe in Landessprache",
    hintEn: "Localized light color",
  },
  {
    key: "speaker",
    token: "{speaker}",
    group: "context",
    kind: "context",
    labelDe: "Sprecher",
    labelEn: "Speaker",
    hintDe: "Erkannte Person aus Klar Voice (leer wenn unbekannt)",
    hintEn: "Recognized Klar Voice speaker (empty if unknown)",
  },
  {
    key: "default",
    token: "{default}",
    group: "context",
    kind: "context",
    labelDe: "Standard-Satz",
    labelEn: "Default line",
    hintDe: "Klars normale Antwort – ideal zum Einrahmen",
    hintEn: "Klar’s built-in sentence for wrapping",
  },
];

export type ReplyPreset = {
  id: string;
  labelDe: string;
  labelEn: string;
  templateDe: string;
  templateEn: string;
  domains?: string[];
  intents?: string[];
};

export const REPLY_PRESETS: ReplyPreset[] = [
  {
    id: "climate-both",
    labelDe: "Soll + Ist (Celsius)",
    labelEn: "Setpoint + current",
    templateDe: "Im {area} steht die Heizung auf {setpoint} {unit} – aktuell sind es {current_temp} {unit}.",
    templateEn: "In {area}, heating is set to {setpoint} {unit} — currently {current_temp} {unit}.",
    domains: ["climate"],
  },
  {
    id: "climate-setpoint",
    labelDe: "Nur Sollwert",
    labelEn: "Setpoint only",
    templateDe: "Im {area} ist die Heizung auf {setpoint} {unit} eingestellt.",
    templateEn: "In {area}, heating is set to {setpoint} {unit}.",
    domains: ["climate"],
  },
  {
    id: "climate-current-short",
    labelDe: "Kurz (nur Grad)",
    labelEn: "Short (degrees)",
    templateDe: "Im {area} sind es {current_temp} {unit_short}.",
    templateEn: "It is {current_temp} {unit_short} in {area}.",
    domains: ["climate"],
    intents: ["HassClimateGetTemperature"],
  },
  {
    id: "climate-current-explicit",
    labelDe: "Raum + Einheit",
    labelEn: "Room + unit",
    templateDe: "Im {area} hat es gerade {current_temp} {unit}.",
    templateEn: "It is currently {current_temp} {unit} in {area}.",
    domains: ["climate"],
    intents: ["HassClimateGetTemperature"],
  },
  {
    id: "light-short",
    labelDe: "Kurz & knapp",
    labelEn: "Short & crisp",
    templateDe: "{target} ist {state}.",
    templateEn: "{target} is {state}.",
    domains: ["light", "switch", "fan"],
  },
  {
    id: "light-room",
    labelDe: "Mit Raum",
    labelEn: "With room",
    templateDe: "Im {area} ist {name} jetzt {state}.",
    templateEn: "In {area}, {name} is now {state}.",
    domains: ["light", "switch", "cover", "lock"],
  },
  {
    id: "with-speaker",
    labelDe: "Mit Sprecher",
    labelEn: "With speaker",
    templateDe: "Alles klar {speaker}, {default}",
    templateEn: "Got it {speaker}, {default}",
  },
];

export function presetsForContext(intent?: string, domain?: string): ReplyPreset[] {
  const matched = REPLY_PRESETS.filter((preset) => {
    const byIntent = preset.intents && intent && preset.intents.includes(intent);
    const byDomain = preset.domains && domain && preset.domains.includes(domain);
    const generic = !preset.domains && !preset.intents;
    return Boolean(byIntent || byDomain || generic);
  });
  return matched.length > 0 ? matched : REPLY_PRESETS.slice(-3);
}

export type ReplyToken = {
  raw: string;
  kind: PlaceholderKind;
  key?: string;
  labelDe: string;
  labelEn: string;
};

const BY_TOKEN = new Map(REPLY_PLACEHOLDERS.map((item) => [item.token, item]));

export function parseReplyTokens(template: string): ReplyToken[] {
  const out: ReplyToken[] = [];
  const regex = /(\{[a-z_]+\})/g;
  let last = 0;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(template)) !== null) {
    if (match.index > last) {
      const text = template.slice(last, match.index).trim();
      if (text) {
        out.push({ raw: text, kind: "literal", labelDe: text, labelEn: text });
      }
    }
    const raw = match[1]!;
    const def = BY_TOKEN.get(raw);
    if (def) {
      out.push({ raw, kind: def.kind, key: def.key, labelDe: def.labelDe, labelEn: def.labelEn });
    } else {
      out.push({ raw, kind: "literal", labelDe: raw, labelEn: raw });
    }
    last = match.index + raw.length;
  }
  if (last < template.length) {
    const tail = template.slice(last).trim();
    if (tail) {
      out.push({ raw: tail, kind: "literal", labelDe: tail, labelEn: tail });
    }
  }
  return out;
}

export function serializeReplyTokens(tokens: ReplyToken[]): string {
  return tokens
    .map((tok) => tok.raw.trim())
    .filter(Boolean)
    .join(" ")
    .replace(/\s+([.,!?;:])/g, "$1");
}

export function replyStudioCopy(locale: string) {
  const de = locale.toLowerCase().startsWith("de");
  return {
    de,
    actionButton: de ? "Antwort anpassen" : "Customize reply",
    drawerTitle: de ? "Antwort dauerhaft umformulieren" : "Customize reply permanently",
    drawerSubtitle: de
      ? "Lege einmal fest, wie Klar nach dieser Aktion antwortet — mit Live-Platzhaltern und ohne LLM-Verzögerung."
      : "Define once how Klar speaks after this action — with live placeholders and zero LLM latency.",
    heardLabel: de ? "Gehörtes Gespräch" : "Heard conversation",
    previousReply: de ? "Bisherige Antwort" : "Current reply",
    existingRuleBadge: de ? "Vorhandene Regel wird bearbeitet" : "Editing existing rule",
    newRuleBtn: de ? "Stattdessen neue Regel" : "Create new rule instead",
    stepMatcher: de ? "Regel / Matcher" : "Rule / Matcher",
    stepMatcherHint: de ? "Für welche Gespräche soll dein Antwort-Schema ab sofort gelten?" : "Which conversations should use this reply schema from now on?",
    stepAction: de ? "Aktion" : "Action",
    actionTitle: de ? "Normal ausführen & Antwort umformulieren" : "Execute normally & format reply",
    actionDesc: de
      ? "Die Home-Assistant-Aktion läuft unverändert durch — nur der gesprochene Satz folgt deinem Schema."
      : "Home Assistant runs the action as usual — only the spoken reply uses your template.",
    stepSchema: de ? "Schema / Template" : "Schema / Template",
    stepSchemaHint: de
      ? "Klicke Platzhalter an oder tippe frei. Werte kommen live aus Home Assistant."
      : "Click placeholders or type freely. Values come live from Home Assistant.",
    scopeDevice: de ? "Nur dieses Gerät" : "Only this device",
    scopeRoom: de ? "Dieser Raum" : "This room",
    scopeDomain: de ? "Alle Geräte dieser Art" : "All devices of this type",
    scopeIntent: de ? "Dieser Intent überall" : "This intent everywhere",
    fineTune: de ? "Matcher verfeinern" : "Fine-tune matcher",
    ruleName: de ? "Regelname" : "Rule name",
    presets: de ? "Vorlagen" : "Starter presets",
    templateInputLabel: de ? "Antwort-Schema" : "Reply template",
    templatePlaceholder: de
      ? "z. B. Im {area} steht die Heizung auf {setpoint} {unit}."
      : "e.g. In {area}, heating is set to {setpoint} {unit}.",
    clear: de ? "Leeren" : "Clear",
    groupPlace: de ? "Ort & Gerät" : "Place & Device",
    groupValues: de ? "Werte & Zustand" : "Values & State",
    groupContext: de ? "Kontext" : "Context",
    previewTitle: de ? "Live-Vorschau" : "Live preview",
    previewBefore: de ? "Standard" : "Default",
    previewAfter: de ? "Dein Schema" : "Your schema",
    previewSample: de ? "Live-Daten von" : "Live data from",
    previewLoading: de ? "Berechne Vorschau…" : "Rendering preview…",
    savePermanent: de ? "Dauerhaft speichern" : "Save permanently",
    saving: de ? "Speichere…" : "Saving…",
    savedToast: de ? "Antwort-Regel gespeichert — gilt ab sofort." : "Reply rule saved — active immediately.",
    needMatcher: de ? "Mindestens ein Matcher-Feld (Intent, Domain, Raum, Gerät oder Satz) wählen." : "Pick at least one matcher criterion.",
    needTemplate: de ? "Bitte ein Antwort-Schema mit mindestens einem Wort oder Platzhalter eingeben." : "Please enter a reply template.",
    detecting: de ? "Erkenne Intent & Gerät aus dem Gespräch…" : "Detecting intent & device from conversation…",
  };
}
