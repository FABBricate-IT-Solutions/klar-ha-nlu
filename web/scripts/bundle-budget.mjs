// Bundle budget for the built UI (run after `npm run build`). Package 2.17 splits language
// packs out of the main chunk: first paint must stay under 500 kB gzip (plan acceptance).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const KB = 1024;
const BUDGET = {
  // First paint only (plan acceptance: under 500 kB gzip). Packs + wizard + Voice Studio load later.
  // 1300 kB raw: Command Center Dashboard (parallel-lane Gantt TurnLatencyWaterfall, Home Topology Graph,
  // topbar Profile shortcut, Rules/No-Code Studio, Spatial House Map, and designer Timelines; gzip stays ~385 kB of 500 kB).
  entry: { raw: 1300 * KB, gzip: 500 * KB },
  // All JS including on-demand locale/wizard chunks. Raised vs the old single-chunk
  // 2947/790 budget because the split adds many small files; first load is gated above.
  // 6.7: live/history chunk + short English FALLBACK keys in every chrome pack (parity CI).
  // 6.8: result-metrics chunk + weekly rejection FALLBACK keys in every chrome pack.
  // First-paint entry stays gated above; packs stay shared FALLBACKS, not unique translations.
  // 1448: journalHint now names the heard sentence — one clause in each of the 67 locale packs.
  // 4096: recharts 3.11.3 adds about 6 kB raw. Gzip stays under 1448.
  // 4112: the custom system prompt adds a label and a translated hint to each locale pack, about 16 kB raw.
  // 4240/1480: 4176 texts that were still English are translated in 64 languages, about 95 kB raw.
  // 4280/1480: those translations were shortened or the wrong sentence; the repaired texts add about 24 kB raw.
  // A browser loads one locale pack, so first paint does not change.
  // 4320/1495 JS + 142/24 CSS: Lotse drawer overhaul (lazy-loaded off first paint — entry shrunk ~37 kB),
  // structured choices/health/tool/consent cards, desktop topbar nav, and semantic decision badges.
  // 4380/1510 JS + 150/26 CSS: Next-gen telemetry correlation suite + global Cmd+K palette (both lazy-loaded
  // off first paint — entry stays well under 500 kB gzip) and atmospheric hero/KPI/correlation surface styles.
  // 4420/1525 JS + 162/27 CSS: Milestone 2 visual Signal-Rail Studio & Pattern Builder + Milestone 4
  // Dual-Engine Lotse Conversational Onboarding split-pane styles (gzip CSS stays under 27 kB).
  // 4455/1540 JS: opt-in web_lookup and news_briefing switch labels/hints synced across all 65 lazy
  // locale packs (~22 kB raw / ~14 kB gzip total; browsers load one pack, first-paint entry stays under 500 kB gzip).
  // 166/27 CSS: pinned Lotse approval bar and consent-state composer styles (~0.5 kB raw).
  // 4490/1555 JS: 3 localized Lotse approval UI strings translated across all 65 lazy locale packs
  // plus 67-language consent reply vocabulary (~32 kB raw / ~10 kB gzip total; first-paint entry unchanged).
  // 4580/1575 JS + 175/28 CSS: lazy-loaded Klar Voice Studio (VoicePage, waveform A/B scrubber, guided
  // browser/satellite enrollment, satellite policies, Replay Lab, ONNX model manager; first-paint entry stays < 500 kB gzip).
  // 4595/1580 JS + 185/30 CSS: Klar Voice Studio UI polish (studio masthead, visual signal-pipeline strip,
  // dark inline audio player, session filters, active-first satellite cards, and custom dark selects/sliders).
  // 4605/1580 JS: Klar Voice release hardening (delete confirmation dialog, authenticated LAN audio playback,
  // Replay Lab threshold apply, secret-configured indicators, and full DE/EN localization in lazy Voice chunk).
  // 4645/1595 JS + 192/32 CSS: Dashboard Command Center, gradient/labeled charts, safe-zone scatter,
  // mirrored VoiceWaveform, Settings Studio overhaul (Doctor bento, Backup dropzone, tactile rows),
  // and designer Conversation/Voice Timelines with inline mini-waveforms & event traces (first-paint gzip ~369 kB / 500 kB).
  // 4680/1610 JS + 204/34 CSS: Klar Voice Setup Wizard (Local ONNX STT Whisper/Parakeet/Cohere + CPU/GPU/NPU/Hybrid
  // accelerator UI), VoiceModelsCard STT catalog, Spatial House Constellation, and mobile safe-area/iframe polish.
  // 4730/1625 JS: lazy-loaded No-Code Reply Format Studio (ReplyFormatDrawer + ReplyTemplateEditor)
  // plus 2 format_reply i18n keys synced across 65 lazy locale packs (first-paint entry stays 1272 kB / 382 kB gzip).
  // 4795/1645 JS + 208/35 CSS: lazy-loaded RBAC Access & Roles Studio (Role Studio, People, Groups,
  // Live Permission Simulator + Matrix) with 3-state Allow/Confirm/Deny controls (first-paint entry stays ~1272 kB / 382 kB gzip).
  // 4825/1645 JS + 208/35 CSS: native L10n for saveNow, Access & Roles, and Reply Format Studio keys
  // across all 65 lazy locale packs (browsers load 1 pack; first-paint entry stays 1273.5 kB / 382.5 kB gzip).
  // 4990/1705 JS: lazy-loaded Klar Voice Auto-Benchmark (CPU/GPU/NPU/Hybrid), Unified Rust TTS Engine
  // (Kokoro/NeuTTS-Mini/MingTTS/QwenTTS), Automatic STT Trainer cards, and 25 native voice UI keys
  // translated across all 67 locales (browsers load 1 lazy pack; first-paint entry stays ~384 kB / 500 kB gzip).
  // 5050/1720 JS + 218/36 CSS: lazy-loaded TTS Voice Studio (Standard Voices browser, Saved Voices library,
  // browser WAV mic recorder, Voice Cloning & Voice Design panels; first-paint entry stays ~384 kB / 500 kB gzip).
  // 5350/1830 JS: 48 new localized UI keys (TTS Voice Studio, Piper/PicoTTS/Supertonic/PocketTTS/QwenTTS,
  // My Profile studio, 3-zone speaker threshold slider, RBAC group satellite policies, LED indicator,
  // parallel-lane latency waterfall) synced across all 67 lazy locale packs (~250 kB raw / ~80 kB gzip
  // across 65 on-demand locale chunks; browsers load 1 pack, first-paint entry stays 1286.6 kB / 386.4 kB gzip).
  // 5460/1865 JS + 236/40 CSS: lazy-loaded Built-in Klar Rust LLM Studio (GGUF + ONNX GPU/NPU/Hybrid +
  // Gemma 4 E2B/E4B), 1-Click Lotse Auto-Config, RBAC Group Simulator & Access Matrix, Smartphone & Browser
  // Assist satellite card, and lazy-loaded Conversations Studio CSS (sticky condensed left timeline rail,
  // per-person KV-slot strip, guarded tool call badges, infinite scroll & mobile quick-jump sheet).
  // Code-splitting SettingsPage, RulesPage, HousePage, ConversationsPage & ParsePage slashed first-paint
  // entry by ~315 kB raw / ~96 kB gzip (now ~981 kB raw / ~293 kB gzip vs 500 kB gzip gate!).
  js: { raw: 5460 * KB, gzip: 1865 * KB },
  css: { raw: 236 * KB, gzip: 40 * KB },
};

const assets = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "dist", "assets");
if (!fs.existsSync(assets)) {
  console.error("web/dist/assets is missing: run `npm run build` first.");
  process.exit(1);
}

const kb = (bytes) => `${(bytes / KB).toFixed(1)} kB`;
let failed = false;

const indexHtml = path.resolve(assets, "..", "index.html");
const html = fs.existsSync(indexHtml) ? fs.readFileSync(indexHtml, "utf8") : "";
const entryMatch = html.match(/assets\/(index-[^"']+\.js)/);
const entryName = entryMatch?.[1];
if (!entryName) {
  console.error("entry: could not find the index-*.js script in dist/index.html");
  failed = true;
} else {
  const buffer = fs.readFileSync(path.join(assets, entryName));
  const raw = buffer.length;
  const gzip = gzipSync(buffer, { level: 9 }).length;
  const over = raw > BUDGET.entry.raw || gzip > BUDGET.entry.gzip;
  failed ||= over;
  console.log(
    `${over ? "OVER " : "ok   "}entry ${entryName}  raw ${kb(raw)} of ${kb(BUDGET.entry.raw)}  gzip ${kb(gzip)} of ${kb(BUDGET.entry.gzip)}`,
  );
}

for (const [kind, limit] of Object.entries({ js: BUDGET.js, css: BUDGET.css })) {
  const files = fs.readdirSync(assets).filter((name) => name.endsWith(`.${kind}`));
  if (files.length === 0) {
    console.error(`${kind}: no file in dist/assets, the build output changed shape.`);
    failed = true;
    continue;
  }
  const contents = files.map((name) => fs.readFileSync(path.join(assets, name)));
  const raw = contents.reduce((sum, buffer) => sum + buffer.length, 0);
  const gzip = contents.reduce((sum, buffer) => sum + gzipSync(buffer, { level: 9 }).length, 0);
  const over = raw > limit.raw || gzip > limit.gzip;
  failed ||= over;
  console.log(
    `${over ? "OVER " : "ok   "}${kind.padEnd(4)} ${files.length} file(s)  raw ${kb(raw)} of ${kb(limit.raw)}  gzip ${kb(gzip)} of ${kb(limit.gzip)}`,
  );
}
if (failed) {
  console.error("Bundle budget exceeded. Shrink the bundle, or raise the limit in scripts/bundle-budget.mjs and say why.");
  process.exit(1);
}
