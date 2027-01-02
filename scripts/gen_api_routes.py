#!/usr/bin/env python3
"""Generate the HTTP route index in docs/en/api.md and docs/api.md from the router.

Source of truth: `.route(...)` registrations under `src/io/` (excluding `*_tests.rs`),
plus the capability table in `src/io/auth.rs`. Re-run after adding a route; CI /
`scripts/check_generated.sh` fail when the docs lag.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
IO = ROOT / "src" / "io"
AUTH = IO / "auth.rs"
BEGIN = "<!-- BEGIN GENERATED ROUTES -->"
END = "<!-- END GENERATED ROUTES -->"

# One-line purpose per path (English). German twin uses DE_BLURB.
BLURB: dict[str, str] = {
    "/": "React operator UI (or redirect into `web/dist`).",
    "/api/v2/health": "Public build identity, home age, overlay, LLM, Wyoming, ops counters (no token).",
    "/api/v2/setup/token": "Supervisor/loopback claim of the auto-minted write token (fresh App install).",
    "/api/v2/parse": "V2 parse (`schema_version: \"2.0\"`).",
    "/api/settings": "Engine settings store (GET/POST full, PATCH partial).",
    "/api/custom": "Custom phrase list.",
    "/api/entities": "Home graph listing; POST tags / aliases / preferred / area.",
    "/api/gaps": "Calibration leftovers and rooms.",
    "/api/dashboard": "Operator dashboard payload for the React UI.",
    "/api/v2/result-metrics/export": "Redacted weekly result metrics (decision mix, top rejections, matcher hit rates).",
    "/api/ui": "Persistent UI chrome state under the overlay.",
    "/api/assignment/apply": "Apply room-assignment suggestions.",
    "/api/assignment/undo": "Undo the last assignment batch.",
    "/api/bundle": "Support-bundle status; DELETE clears it.",
    "/api/bundle/clear": "Clear the support-bundle protocol (POST alias).",
    "/api/bundle/entries": "List or delete recorded turns.",
    "/api/bundle/dataset": "Download marked-wrong cases as nlu_expect YAML with redacted home snippets.",
    "/api/bundle/protocol": "Download the redacted JSONL protocol.",
    "/api/v2/conversations": "Conversation journal (last 200 turns / 24 h).",
    "/api/v2/conversations/page": "Cursor-paginated conversation journal with optional speaker, decision, and search filters.",
    "/api/v2/conversations/live": "SSE stream of journal turns (snapshot, then each new turn).",
    "/api/v2/conversations/{id}": "Turns for one conversation id.",
    "/api/v2/conversations/mark-wrong": "Mark a journal turn with the intended intent/target; export an nlu_expect case.",
    "/api/v2/wrong-cases": "List operator-marked regression cases.",
    "/api/v2/wrong-cases/dataset": "Download marked-wrong cases as nlu_expect YAML.",
    "/api/v2/wrong-cases/dry-run": "Dry-run saved per-home regression cases against the live engine.",
    "/api/v2/wrong-cases/update-dialog": "After an engine update: how many saved cases changed, and which sentences.",
    "/api/v2/last-turn": "Newest journal turn, or null.",
    "/api/v2/home": "Live home-graph push from the Home Assistant integration.",
    "/api/v2/home/states": "Incremental live-state patch for changed Home Assistant entities.",
    "/api/v2/languages": "Locales that can be picked (tier + offered).",
    "/api/v2/intents": "Known intent name list.",
    "/api/lang/overlay": "User language overlay + custom sentences.",
    "/api/lang/preview": "Parse with unsaved overlay; does not install.",
    "/api/lang/explain": "Preview plus stages / evidence / matched custom.",
    "/api/lang/rollback": "Restore a previous overlay history row.",
    "/api/v2/policies": "Rules tab policy bundle.",
    "/api/v2/policies/catalog": "Built-in match catalog and safety seeds.",
    "/api/v2/policies/evaluate": "Dry-run parse against optional policies.",
    "/api/v2/policies/preview-turns": "Count how many recent journal turns a draft rule would match.",
    "/api/v2/policies/history": "List prior house-rule bundle snapshots.",
    "/api/v2/policies/rollback": "Restore a prior house-rule bundle from history.",
    "/api/v2/policies/trainer-context": "Trainer context stub for the Rules LLM.",
    "/api/v2/policies/propose/validate": "Validate a trainer proposal without applying.",
    "/api/v2/rbac": "Read or write RBAC roles, groups, and user role bindings.",
    "/api/v2/rbac/evaluate": "Simulate RBAC permissions for a user, utterance, or target.",
    "/api/v2/policies/trainer/chat": "Trainer chat SSE (write token).",
    "/api/v2/policies/trainer/consent": "Approve or deny a pending trainer write tool.",
    "/api/v2/settings/history": "List prior engine settings snapshots.",
    "/api/v2/settings/rollback": "Restore prior engine settings from history.",
    "/api/v2/session/undo-priors": "Stamp prior brightness/position/temperature/volume onto the last execute so undo can restore them.",
    "/api/v2/speech/render": "Post-execute speech from an HA state snapshot.",
    "/api/v2/speech/preview": "Live preview of a format_reply speech template with placeholders.",
    "/api/v2/speech/asr_boost": "Ranked Whisper bias terms for external STT.",
    "/api/v2/lookup": "Opt-in Wikidata/Wikipedia factual lookup (`web_lookup`).",
    "/api/v2/lookup/ground": "Check whether an LLM reply stays grounded in lookup facts.",
    "/api/v2/news/prepare": "Opt-in news briefing feed fetch or story read-aloud (`news_briefing`).",
    "/api/v2/news/compose": "Compose spoken news briefing reply with fallback and language nudge.",
    "/api/v2/settings/backup": "Download allowlisted settings tar.gz.",
    "/api/v2/settings/restore": "Restore from a settings backup archive.",
    "/api/v2/llm/endpoint": "OpenAI-compatible upstream config (never returns the key).",
    "/api/v2/llm/local/status": "Native pure-Rust local GGUF LLM status, SIMD/threads, KV prefix cache, and downloadable models.",
    "/api/v2/llm/local/unload": "Unload the active native pure-Rust local GGUF LLM from memory.",
    "/api/v2/llm/kv-slots": "Inspect or reset all per-person LLM conversation contexts and KV prefix cache slots.",
    "/api/v2/llm/kv-slots/{slot}": "Reset one person's LLM conversation context and KV prefix cache slot.",
    "/api/v2/llm/guard-tool": "Evaluate a proposed chat-hit LLM tool call against Klar RBAC, house policies, and risky-action guards.",
    "/api/v2/llm/voice": "Personality preview (flavor + refine prompt).",
    "/api/v2/llm/custom-voice": "Generate a custom voice block via the endpoint LLM.",
    "/api/v2/llm/models": "List models from a caller-named upstream (write).",
    "/api/v2/llm/probe": "Live latency, voice-grade and think-tag trap probe for an LLM endpoint.",
    "/api/v2/llm/chat": "Raw chat / SSE against the engine LLM.",
    "/api/v2/llm/evaluate": "Evaluate Home Assistant AI Task decision questions (`noul`, `choice`, `score`) with normalized probabilities.",
    "/api/v2/llm/refine": "Engine-owned refine of finished NLU speech.",
    "/api/v2/llm/assist": "Engine-owned Yarn/chat/RAG/calendar/news assist.",
    "/api/v2/onboarding/interview": "Deterministic offline onboarding interview state machine and preference extractor.",
    "/api/v2/onboarding/auto-configure": "Lotse one-click hardware-aware auto-configuration for NLU, Klar Voice, LRU cache, and built-in Rust LLM.",
    "/api/v2/voice/status": "Klar Voice health, redacted settings, HA discovery, ONNX models, and recent speaker.",
    "/api/v2/voice/settings": "Klar Voice runtime settings (GET/PATCH).",
    "/api/v2/voice/ha": "Cached Home Assistant discovery for satellites, persons, calendars, and media players.",
    "/api/v2/voice/ha/refresh": "Trigger immediate Home Assistant state discovery refresh for Klar Voice.",
    "/api/v2/voice/models": "List Klar Voice ONNX models with install status and download progress.",
    "/api/v2/voice/models/download-all": "Download all missing Klar Voice ONNX models with SHA-256 verification.",
    "/api/v2/voice/models/{id}/download": "Download one Klar Voice ONNX model and hot-reload the runtime.",
    "/api/v2/voice/models/{id}/upload": "Upload a local `.onnx` model file manually and hot-reload the runtime.",
    "/api/v2/voice/models/{id}": "Remove an installed Klar Voice ONNX model file.",
    "/api/v2/voice/people": "List or create enrolled household people for speaker recognition.",
    "/api/v2/voice/people/{id}": "Update or delete a household person and their voiceprint.",
    "/api/v2/voice/satellites": "List discovered Assist satellites with per-device Voice Match policies.",
    "/api/v2/voice/satellites/{id}": "Update per-satellite Voice Match, isolation, trimming, and EOS settings.",
    "/api/v2/voice/satellites/{id}/enroll/start": "Start guided voice enrollment via a Home Assistant Assist satellite.",
    "/api/v2/voice/satellites/{id}/enroll/prompt": "Re-open a satellite microphone with a spoken enrollment prompt.",
    "/api/v2/voice/satellites/{id}/enroll/stop": "Stop satellite voice enrollment and optionally save the collected speech.",
    "/api/v2/voice/satellites/{id}/test-feedback": "Trigger a Voice Guard or Authz reject sound/speech test cue on a satellite.",
    "/api/v2/voice/satellites/{id}/test-led": "Flash the satellite's configured LED ring with a person's Klar color and visual effect.",
    "/api/v2/voice/sounds/{name}": "Public synthesized 16 kHz PCM WAV feedback cues (`reject.wav`, `authz_denied.wav`).",
    "/api/v2/voice/live": "SSE stream of live Klar Voice speaker, satellite, enrollment, and model events.",
    "/api/v2/voice/logs": "Recent Klar Voice ring-buffer diagnostic log entries.",
    "/api/v2/voice/enroll/passage": "Language-specific reading sentences for guided voice enrollment.",
    "/api/v2/voice/people/{id}/enroll/start": "Start browser microphone guided enrollment for a person.",
    "/api/v2/voice/people/{id}/enroll/chunk": "Stream 16 kHz PCM audio chunks into an active browser enrollment session.",
    "/api/v2/voice/people/{id}/enroll/finish": "Finalize and persist a browser enrollment voice sample.",
    "/api/v2/voice/people/{id}/samples": "Upload a WAV voice sample for a person.",
    "/api/v2/voice/people/{id}/samples/{sample_id}/audio": "Stream a stored enrollment WAV sample for playback.",
    "/api/v2/voice/people/{id}/samples/{sample_id}": "Delete an enrollment WAV sample and rebuild the person's voiceprint.",
    "/api/v2/voice/sessions": "List captured Wyoming STT voice sessions with waveforms and timelines.",
    "/api/v2/voice/sessions/{id}": "Fetch or delete a captured voice session.",
    "/api/v2/voice/sessions/{id}/audio": "Stream raw or cleaned/isolated WAV audio for a captured session.",
    "/api/v2/voice/sessions/{id}/assign": "Assign a captured session recording to a person as a calibration voice sample.",
    "/api/v2/voice/sessions/{id}/replay": "Dry-run Voice Match replay of a captured session with custom thresholds.",
    "/api/v2/voice/benchmark": "Inspect or run live hardware auto-benchmarks (CPU/GPU/NPU/Hybrid) and auto-select fastest STT and TTS engines.",
    "/api/v2/voice/presets/turbo": "Compute or apply the one-click Turbo low-latency preset (0.14s EOS, live-streamed STT, streaming TTS, warm cache).",
    "/api/v2/voice/stt-trainer": "Inspect automatic STT Trainer confusion rules, Tier-1 boost terms, verified dataset, and WER metrics.",
    "/api/v2/voice/stt-trainer/auto-train": "Trigger automatic STT self-finetuning harvest across WrongCases, Voice Sessions, and HomeGraph.",
    "/api/v2/voice/stt-trainer/rules": "Add a manual STT confusion repair rule and promote its target to Tier-1 ASR boost.",
    "/api/v2/voice/stt-trainer/rules/{heard}": "Delete an STT Trainer confusion repair rule.",
    "/api/v2/voice/stt-trainer/correct": "Submit a corrected session transcript to learn confusion rules and append a verified training sample.",
    "/api/v2/voice/tts/status": "Inspect unified Rust TTS engines (Kokoro, Piper, PicoTTS, NeuTTS-Mini, MingTTS, QwenTTS, Supertonic, PocketTTS), voices, and reply cache.",
    "/api/v2/voice/tts/voices": "List standard voices, saved voice profiles, and per-model capabilities, or save a Standard, Cloned, or Designed TTS voice.",
    "/api/v2/voice/tts/voices/{id}": "Delete a saved TTS voice profile and its stored reference audio.",
    "/api/v2/voice/tts/voices/{id}/activate": "Load and activate a saved TTS voice profile as Klar's active voice.",
    "/api/v2/voice/tts/voices/{id}/export": "Export a saved TTS voice profile (including embedded base64 reference WAV) as portable JSON.",
    "/api/v2/voice/tts/synthesize": "Synthesize speech via the unified Rust TTS engine returning WAV or raw PCM with latency headers.",
    "/api/v2/voice/tts/stream": "Stream low-TTFB chunked WAV or raw PCM audio from the unified Rust TTS engine with server-side resampling.",
    "/api/v2/voice/tts/cache/clear": "Clear the in-memory TTS reply audio cache and reload local Kokoro/Piper ONNX sessions.",
    "/api/v2/voice/asr-boost/verify": "Verify multi-tier STT Boost coverage across all Klar command domains with noise-leak checks.",
}

DE_BLURB: dict[str, str] = {
    "/": "React-Operator-UI (oder Redirect nach `web/dist`).",
    "/api/v2/health": "Öffentliche Build-Identität, Home-Alter, Overlay, LLM, Wyoming, Ops-Zähler (ohne Token).",
    "/api/v2/setup/token": "Supervisor/Loopback holt das automatisch erzeugte Schreib-Token (frische App-Installation).",
    "/api/v2/parse": "V2-Parse (`schema_version: \"2.0\"`).",
    "/api/settings": "Engine-Settings-Store (GET/POST vollständig, PATCH partiell).",
    "/api/custom": "Liste der Custom-Phrasen.",
    "/api/entities": "Home-Graph; POST Tags / Aliase / preferred / area.",
    "/api/gaps": "Kalibrierungs-Rest und Räume.",
    "/api/dashboard": "Dashboard-Payload für die React-UI.",
    "/api/v2/result-metrics/export": "Redigierte Wochen-Ergebnis-Metriken (Entscheidungs-Mix, Top-Ablehnungen, Matcher-Treffer).",
    "/api/ui": "Persistenter UI-Zustand im Overlay.",
    "/api/assignment/apply": "Raum-Zuordnungsvorschläge anwenden.",
    "/api/assignment/undo": "Letzten Assignment-Batch rückgängig.",
    "/api/bundle": "Support-Bundle-Status; DELETE leert ihn.",
    "/api/bundle/clear": "Support-Bundle-Protokoll leeren (POST-Alias).",
    "/api/bundle/entries": "Aufgezeichnete Turns listen oder löschen.",
    "/api/bundle/dataset": "Als falsch markierte Fälle als nlu_expect-YAML mit redigiertem Home-Ausschnitt laden.",
    "/api/bundle/protocol": "Redigiertes JSONL-Protokoll laden.",
    "/api/v2/conversations": "Gesprächsjournal (letzte 200 Turns / 24 h).",
    "/api/v2/conversations/page": "Cursor-paginiertes Gesprächsjournal mit optionalen Sprecher-, Entscheidungs- und Suchfiltern.",
    "/api/v2/conversations/live": "SSE-Stream der Journal-Turns (Snapshot, dann jeder neue Turn).",
    "/api/v2/conversations/{id}": "Turns einer Conversation-ID.",
    "/api/v2/conversations/mark-wrong": "Journal-Turn mit gemeintem Intent/Ziel markieren; nlu_expect-Fall exportieren.",
    "/api/v2/wrong-cases": "Vom Operator markierte Regressionsfälle listen.",
    "/api/v2/wrong-cases/dataset": "Als falsch markierte Fälle als nlu_expect-YAML laden.",
    "/api/v2/wrong-cases/dry-run": "Gespeicherte Haus-Regressionsfälle trocken gegen die laufende Engine laufen lassen.",
    "/api/v2/wrong-cases/update-dialog": "Nach Engine-Update: wie viele gespeicherte Fälle sich ändern, und welche Sätze.",
    "/api/v2/last-turn": "Neuester Journal-Turn, oder null.",
    "/api/v2/home": "Live-Home-Graph von der Home-Assistant-Integration.",
    "/api/v2/home/states": "Inkrementelles Live-Status-Update für geänderte Home-Assistant-Entitäten.",
    "/api/v2/languages": "Wählbare Locales (Tier + offered).",
    "/api/v2/intents": "Liste der bekannten Intent-Namen.",
    "/api/lang/overlay": "Sprach-Overlay + Custom-Sätze.",
    "/api/lang/preview": "Parse mit ungespeichertem Overlay; installiert nicht.",
    "/api/lang/explain": "Preview plus Stages / Evidence / matched custom.",
    "/api/lang/rollback": "Frühere Overlay-History-Zeile wiederherstellen.",
    "/api/v2/policies": "Policy-Bundle der Rules-Registerkarte.",
    "/api/v2/policies/catalog": "Eingebauter Match-Katalog und Safety-Seeds.",
    "/api/v2/policies/evaluate": "Dry-Run-Parse gegen optionale Policies.",
    "/api/v2/policies/preview-turns": "Zählt, wie viele jüngste Journal-Turns eine Entwurfsregel treffen würde.",
    "/api/v2/policies/history": "Frühere Hausregel-Snapshots listen.",
    "/api/v2/policies/rollback": "Früheres Hausregel-Bundle aus der Historie wiederherstellen.",
    "/api/v2/policies/trainer-context": "Trainer-Kontext für das Rules-LLM.",
    "/api/v2/policies/propose/validate": "Trainer-Vorschlag prüfen, ohne anzuwenden.",
    "/api/v2/rbac": "RBAC-Rollen, Gruppen und Benutzerzuweisungen lesen oder speichern.",
    "/api/v2/rbac/evaluate": "RBAC-Berechtigungen für Person, Satz oder Ziel live prüfen.",
    "/api/v2/policies/trainer/chat": "Trainer-Chat SSE (Write-Token).",
    "/api/v2/policies/trainer/consent": "Ausstehende Trainer-Write-Tools freigeben oder ablehnen.",
    "/api/v2/settings/history": "Frühere Engine-Settings-Snapshots listen.",
    "/api/v2/settings/rollback": "Frühere Engine-Settings aus der Historie wiederherstellen.",
    "/api/v2/session/undo-priors": "Vorherige Helligkeit/Position/Temperatur/Lautstärke auf den letzten Execute stempeln, damit Undo sie wiederherstellen kann.",
    "/api/v2/speech/render": "Sprache nach Execute aus HA-Zustandsschnappschuss.",
    "/api/v2/speech/preview": "Live-Vorschau für ein Antwort-Schema (format_reply) mit Platzhaltern.",
    "/api/v2/speech/asr_boost": "Whisper-Bias-Liste für externes STT.",
    "/api/v2/lookup": "Opt-in Fakten-Lookup über Wikidata/Wikipedia (`web_lookup`).",
    "/api/v2/lookup/ground": "Prüft, ob eine LLM-Antwort in den Lookup-Fakten belegt ist.",
    "/api/v2/news/prepare": "Opt-in Nachrichten-Abruf oder Artikel-Vorlesen (`news_briefing`).",
    "/api/v2/news/compose": "Baut die gesprochene Nachrichten-Antwort mit Fallback und Rückfrage.",
    "/api/v2/settings/backup": "Allowlistetes Settings-tar.gz laden.",
    "/api/v2/settings/restore": "Settings aus Backup-Archiv wiederherstellen.",
    "/api/v2/llm/endpoint": "OpenAI-kompatibler Upstream (Key nie im GET).",
    "/api/v2/llm/local/status": "Status der eingebauten Rust-GGUF-LLM-Engine, SIMD/Threads, KV-Prefix-Cache und ladbare Modelle.",
    "/api/v2/llm/local/unload": "Aktives lokales Rust-GGUF-LLM aus dem Arbeitsspeicher entladen.",
    "/api/v2/llm/kv-slots": "Alle personenbezogenen LLM-Gesprächskontexte und KV-Prefix-Cache-Slots abfragen oder leeren.",
    "/api/v2/llm/kv-slots/{slot}": "Einen einzelnen Personen-Kontext- und KV-Prefix-Cache-Slot zurücksetzen.",
    "/api/v2/llm/guard-tool": "Einen vorgeschlagenen LLM-Tool-Aufruf bei Chat-Treffern über Klar-RBAC, Hausregeln und Risiko-Guard prüfen.",
    "/api/v2/llm/voice": "Persönlichkeits-Vorschau (Flavor + Refine-Prompt).",
    "/api/v2/llm/custom-voice": "Custom-Voice-Block über das Endpoint-LLM erzeugen.",
    "/api/v2/llm/models": "Modelle eines genannten Upstreams listen (Write).",
    "/api/v2/llm/probe": "Live-Latenz-, Voice-Grade- und Think-Tag-Test für einen LLM-Endpunkt.",
    "/api/v2/llm/chat": "Rohes Chat/SSE gegen das Engine-LLM.",
    "/api/v2/llm/evaluate": "Bewertet Home-Assistant-Entscheidungsfragen (`noul`, `choice`, `score`) mit normierten Wahrscheinlichkeiten.",
    "/api/v2/llm/refine": "Engine-eigenes Refine fertiger NLU-Sprache.",
    "/api/v2/llm/assist": "Engine-eigenes Yarn/Chat/RAG/Kalender/News-Assist.",
    "/api/v2/onboarding/interview": "Deterministische Offline-Onboarding-Interview-Engine und Präferenz-Extraktion.",
    "/api/v2/onboarding/auto-configure": "Automatische Lotse-Einrichtung für NLU, Klar Voice, LRU-Cache und eingebautes Rust-LLM.",
    "/api/v2/voice/status": "Klar-Voice-Status, redigierte Einstellungen, HA-Discovery, ONNX-Modelle und letzter Sprecher.",
    "/api/v2/voice/settings": "Klar-Voice-Einstellungen (GET/PATCH).",
    "/api/v2/voice/ha": "Zwischengespeicherte HA-Discovery für Satelliten, Personen, Kalender und Mediaplayer.",
    "/api/v2/voice/ha/refresh": "Sofortige HA-Zustands-Discovery für Klar Voice anstoßen.",
    "/api/v2/voice/models": "Klar-Voice-ONNX-Modelle mit Installationsstatus und Download-Fortschritt listen.",
    "/api/v2/voice/models/download-all": "Alle fehlenden Klar-Voice-ONNX-Modelle mit SHA-256-Prüfung laden.",
    "/api/v2/voice/models/{id}/download": "Ein Klar-Voice-ONNX-Modell laden und die Laufzeit live neu laden.",
    "/api/v2/voice/models/{id}/upload": "Lokale `.onnx`-Modelldatei manuell hochladen und live aktivieren.",
    "/api/v2/voice/models/{id}": "Installierte Klar-Voice-ONNX-Modelldatei löschen.",
    "/api/v2/voice/people": "Haushaltspersonen für die Sprechererkennung listen oder anlegen.",
    "/api/v2/voice/people/{id}": "Haushaltsperson samt Stimmprofil bearbeiten oder löschen.",
    "/api/v2/voice/satellites": "Erkannte Assist-Satelliten mit gerätespezifischen Voice-Match-Policies listen.",
    "/api/v2/voice/satellites/{id}": "Voice-Match-, Isolations-, Trimming- und EOS-Einstellungen eines Satelliten ändern.",
    "/api/v2/voice/satellites/{id}/enroll/start": "Geführtes Stimm-Training über einen HA-Assist-Satelliten starten.",
    "/api/v2/voice/satellites/{id}/enroll/prompt": "Satelliten-Mikrofon erneut mit gesprochener Trainingsaufforderung öffnen.",
    "/api/v2/voice/satellites/{id}/enroll/stop": "Satelliten-Stimm-Training beenden und gesammelte Sprache optional speichern.",
    "/api/v2/voice/satellites/{id}/test-feedback": "Voice-Guard- oder Authz-Ablehnungs-Feedback (Ton/Sprache) auf einem Satelliten testen.",
    "/api/v2/voice/satellites/{id}/test-led": "Konfigurierte LED eines Satelliten testweise in der Klar-Farbe und dem gewählten Effekt aufleuchten lassen.",
    "/api/v2/voice/sounds/{name}": "Öffentliche synthetisierte 16-kHz-PCM-WAV-Signaltöne (`reject.wav`, `authz_denied.wav`).",
    "/api/v2/voice/live": "SSE-Stream für Live-Ereignisse (Sprecher, Satelliten, Training, Modell-Downloads).",
    "/api/v2/voice/logs": "Aktuelle Klar-Voice-Diagnose-Logs aus dem Ringpuffer.",
    "/api/v2/voice/enroll/passage": "Sprachabhängige Vorlesesätze für das geführte Stimm-Training.",
    "/api/v2/voice/people/{id}/enroll/start": "Browser-Mikrofon-Training für eine Person starten.",
    "/api/v2/voice/people/{id}/enroll/chunk": "16-kHz-PCM-Audio-Chunks in eine aktive Browser-Trainings-Session streamen.",
    "/api/v2/voice/people/{id}/enroll/finish": "Browser-Stimm-Training abschließen und als Stimmprobe speichern.",
    "/api/v2/voice/people/{id}/samples": "WAV-Stimmprobe für eine Person hochladen.",
    "/api/v2/voice/people/{id}/samples/{sample_id}/audio": "Gespeicherte Trainings-WAV-Stimmprobe streamen.",
    "/api/v2/voice/people/{id}/samples/{sample_id}": "Stimmprobe löschen und das Stimmprofil neu berechnen.",
    "/api/v2/voice/sessions": "Aufgezeichnete Wyoming-STT-Sessions mit Wellenformen und Timelines listen.",
    "/api/v2/voice/sessions/{id}": "Details einer Sprachsession abrufen oder Session löschen.",
    "/api/v2/voice/sessions/{id}/audio": "Rohe oder bereinigte/isolierte WAV-Datei einer Sprachsession streamen.",
    "/api/v2/voice/sessions/{id}/assign": "Aufgezeichnete Session-Aufnahme als Kalibrierungs-Stimmprobe einer Person zuordnen.",
    "/api/v2/voice/sessions/{id}/replay": "Voice-Match-Replay einer Session mit eigenen Schwellwerten ohne Speicherung.",
    "/api/v2/voice/benchmark": "Hardware-Auto-Benchmark (CPU/GPU/NPU/Hybrid) für STT & TTS abrufen oder live starten und Auto-Select anwenden.",
    "/api/v2/voice/presets/turbo": "1-Klick-Turbo-Preset für minimale Latenz berechnen oder anwenden (0,14 s EOS, Live-Streaming-STT, Streaming-TTS & Cache-Vorwärmung).",
    "/api/v2/voice/stt-trainer": "Status des automatischen STT-Trainers (Regeln, Tier-1-Boost, Datensatz, WER-Reduktion) abrufen.",
    "/api/v2/voice/stt-trainer/auto-train": "Automatisches STT-Self-Finetuning über WrongCases, Voice-Sessions und Home-Graph ausführen.",
    "/api/v2/voice/stt-trainer/rules": "Manuelle STT-Korrekturregel hinzufügen und Zielbegriff in Tier-1-ASR-Boost aufnehmen.",
    "/api/v2/voice/stt-trainer/rules/{heard}": "Eine STT-Trainer-Korrekturregel entfernen.",
    "/api/v2/voice/stt-trainer/correct": "Korrigiertes Transkript einreichen, um Verwechslungsregeln und Trainingsdaten automatisch zu lernen.",
    "/api/v2/voice/tts/status": "Status der Rust-TTS-Engine (Kokoro, Piper, PicoTTS, NeuTTS-Mini, MingTTS, QwenTTS, Supertonic, PocketTTS), Stimmen und Cache abrufen.",
    "/api/v2/voice/tts/voices": "Standardstimmen, gespeicherte Stimmprofile und Modell-Fähigkeiten abrufen oder ein Standard-, Klon- oder Design-Profil speichern.",
    "/api/v2/voice/tts/voices/{id}": "Gespeichertes TTS-Stimmprofil inklusive Referenz-Audio löschen.",
    "/api/v2/voice/tts/voices/{id}/activate": "Gespeichertes TTS-Stimmprofil laden und als aktive Klar-Stimme festlegen.",
    "/api/v2/voice/tts/voices/{id}/export": "Gespeichertes TTS-Stimmprofil (inklusive eingebetteter Base64-WAV) als portables JSON exportieren.",
    "/api/v2/voice/tts/synthesize": "Sprachausgabe über die vereinheitlichte Rust-TTS-Engine als WAV oder PCM mit Latenz-Headern erzeugen.",
    "/api/v2/voice/tts/stream": "Sprachausgabe als Chunked-WAV- oder PCM-Stream mit minimaler TTFB und Rust-Resampling aus der TTS-Engine streamen.",
    "/api/v2/voice/tts/cache/clear": "In-Memory-TTS-Antwortcache leeren und lokale Kokoro/Piper-ONNX-Sessions neu laden.",
    "/api/v2/voice/asr-boost/verify": "STT-Boost-Abdeckung über alle Klar-Befehlsdomänen inkl. Rauschfilter-Prüfung verifizieren.",
}

ROUTE_RE = re.compile(
    r'\.route\(\s*"([^"]+)"\s*,\s*((?:[a-z_]+(?:\([^()]*\))?\s*\.?\s*)+)',
    re.I,
)
METHOD_RE = re.compile(r"\b(get|post|put|delete|patch)\(", re.I)
CAP_RE = re.compile(
    r'&Method::(GET|POST|PUT|DELETE|PATCH),\s*"([^"]+)",\s*Capability::(\w+)',
)


def router_routes() -> dict[str, list[str]]:
    """path -> sorted uppercase methods from axum `.route` registrations."""
    found: dict[str, set[str]] = {}
    for path in sorted(IO.glob("*.rs")):
        if "test" in path.name:
            continue
        text = path.read_text(encoding="utf-8")
        cut = text.find("#[cfg(test)]")
        body = text if cut < 0 else text[:cut]
        for match in ROUTE_RE.finditer(body):
            route = match.group(1)
            methods = {m.upper() for m in METHOD_RE.findall(match.group(2))}
            found.setdefault(route, set()).update(methods)
    if not found:
        raise SystemExit("no .route() registrations under src/io/")
    return {path: sorted(methods) for path, methods in sorted(found.items())}


def capabilities() -> dict[tuple[str, str], str]:
    """(METHOD, path) -> capability name from auth.rs ROUTES."""
    text = AUTH.read_text(encoding="utf-8")
    out: dict[tuple[str, str], str] = {}
    for method, path, cap in CAP_RE.findall(text):
        out[(method, path)] = cap
    return out


def render_table(lang: str) -> str:
    routes = router_routes()
    caps = capabilities()
    blurbs = DE_BLURB if lang == "de" else BLURB
    auth_header = "Auth" if lang == "en" else "Auth"
    purpose = "Purpose" if lang == "en" else "Zweck"
    public = "public" if lang == "en" else "öffentlich"
    lines = [
        BEGIN,
        "",
        f"| Method | Path | {auth_header} | {purpose} |",
        "|--------|------|------|---------|",
    ]
    for path, methods in routes.items():
        blurb = blurbs.get(path, "")
        if not blurb:
            raise SystemExit(f"missing {lang} blurb for route {path}")
        for method in methods:
            cap = caps.get((method, path))
            auth = public if cap is None else cap
            lines.append(f"| `{method}` | `{path}` | {auth} | {blurb} |")
    lines.extend(["", END])
    return "\n".join(lines) + "\n"


def replace_block(path: Path, block: str) -> None:
    text = path.read_text(encoding="utf-8")
    if BEGIN not in text or END not in text:
        raise SystemExit(f"{path}: missing {BEGIN} / {END} markers")
    start = text.index(BEGIN)
    stop = text.index(END) + len(END)
    # Keep a single trailing newline after the block.
    after = text[stop:]
    if after.startswith("\n"):
        after = after[1:]
    path.write_text(text[:start] + block + after, encoding="utf-8")


def write_docs() -> None:
    replace_block(ROOT / "docs" / "en" / "api.md", render_table("en"))
    replace_block(ROOT / "docs" / "api.md", render_table("de"))


def main(argv: list[str]) -> int:
    if argv == ["--check"]:
        before_en = (ROOT / "docs" / "en" / "api.md").read_text(encoding="utf-8")
        before_de = (ROOT / "docs" / "api.md").read_text(encoding="utf-8")
        write_docs()
        after_en = (ROOT / "docs" / "en" / "api.md").read_text(encoding="utf-8")
        after_de = (ROOT / "docs" / "api.md").read_text(encoding="utf-8")
        if before_en != after_en or before_de != after_de:
            # restore so --check is non-destructive when used from a test that
            # already copied files; here we rewrite then compare — write back.
            (ROOT / "docs" / "en" / "api.md").write_text(before_en, encoding="utf-8")
            (ROOT / "docs" / "api.md").write_text(before_de, encoding="utf-8")
            print("api route docs are stale; run: python3 scripts/gen_api_routes.py", file=sys.stderr)
            return 1
        return 0
    if argv:
        raise SystemExit("usage: gen_api_routes.py [--check]")
    write_docs()
    print("updated docs/en/api.md and docs/api.md")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
