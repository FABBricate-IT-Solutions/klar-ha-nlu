/** Bilingual (DE/EN) operator copy for the integrated Klar Voice Studio. */

export type VoiceCopy = {
  title: string;
  subtitle: string;
  liveConnected: string;
  liveReconnecting: string;
  tabOverview: string;
  tabPeople: string;
  tabSatellites: string;
  tabSessions: string;
  tabEngine: string;
  wyomingStt: string;
  listening: string;
  offline: string;
  lastSpeaker: string;
  noSpeakerYet: string;
  enrolledVoices: string;
  peopleTotal: string;
  audioPipeline: string;
  asrBoostOn: string;
  asrBoostOff: string;
  setupBannerTitle: string;
  setupBannerBody: string;
  downloadAvailable: string;
  openEngine: string;
  liveFeed: string;
  liveFeedEmpty: string;
  noOnnxNotice: string;
  addPerson: string;
  personNamePlaceholder: string;
  syncHa: string;
  syncing: string;
  enrollVoice: string;
  samples: string;
  noSamples: string;
  uploadWav: string;
  deletePerson: string;
  thingsTitle: string;
  haPerson: string;
  calendar: string;
  todoList: string;
  playlist: string;
  saveChanges: string;
  saved: string;
  satellitesEmpty: string;
  satellitesHint: string;
  voiceMatch: string;
  trimming: string;
  denoise: string;
  voxlockIsolation: string;
  policyLabel: string;
  policyAnyone: string;
  policyEnrolled: string;
  policyPeople: string;
  eosLabel: string;
  eosInherit: string;
  eosFast: string;
  eosDefault: string;
  eosRelaxed: string;
  enrollViaSat: string;
  sessionsEmpty: string;
  sessionsHint: string;
  rawAudio: string;
  cleanAudio: string;
  voxlockBadge: string;
  rejectedBadge: string;
  excisedOther: string;
  assignTitle: string;
  assignPlaceholder: string;
  assignBtn: string;
  replayTitle: string;
  replayRun: string;
  replayRecThr: string;
  replayOtherThr: string;
  modelsTitle: string;
  modelsSubtitle: string;
  installed: string;
  verified: string;
  missing: string;
  download: string;
  downloading: string;
  uploadOnnx: string;
  remove: string;
  upstreamTitle: string;
  upstreamMode: string;
  upstreamUrl: string;
  upstreamModel: string;
  upstreamApiKey: string;
  wyomingHost: string;
  wyomingPort: string;
  autoAsrBoost: string;
  customPrompt: string;
  haBridgeTitle: string;
  haUrl: string;
  haToken: string;
  publishHaSensors: string;
  connected: string;
  disconnected: string;
  tuningTitle: string;
  speakerModel: string;
  defaultLanguage: string;
  finishedSpeaking: string;
  takeShortAnswers: string;
  trailingSilence: string;
  logsTitle: string;
  enrollTitle: string;
  enrollBrowserTab: string;
  enrollSatelliteTab: string;
  enrollUploadTab: string;
  startRecording: string;
  stopAndSave: string;
  cancel: string;
  reopenMic: string;
  otherVoiceIgnored: string;
  enrollmentSaved: string;
  readAloudHint: string;
  browserMicUnavailableTitle: string;
  browserMicUnavailableBody: string;
  switchToSatelliteTab: string;
  switchToUploadTab: string;
  dashboardVoiceCard: string;
  dashboardVoiceOpen: string;
  targetSpeakerKept: string;
  unknownSpeaker: string;
  passthroughTitle: string;
  loadingVoice: string;
  applyThresholds: string;
  applyToSatellite: string;
  inheritGlobal: string;
  thresholdHint: string;
  rejectFeedbackTitle: string;
  rejectFeedbackVoice: string;
  rejectFeedbackAuthz: string;
  rejectFeedbackOff: string;
  rejectFeedbackSound: string;
  rejectFeedbackSpeech: string;
  rejectSoundUrl: string;
  previewSound: string;
  testOnSat: string;
  deletePersonConfirmTitle: string;
  deletePersonConfirmBody: string;
  entriesLabel: string;
  recThresholdLabel: string;
  otherThresholdLabel: string;
  maxSessionLabel: string;
  secretConfiguredPlaceholder: string;
  utterancePausedHint: string;
  chimeCutLabel: string;
  chimeCutAuto: string;
  chimeCutHint: string;
  softwareAgc: string;
};

const EN: VoiceCopy = {
  title: "Klar Voice",
  subtitle: "Speaker recognition, VoxLock target-voice isolation, surgical trimming & Wyoming STT proxy.",
  liveConnected: "Live voice stream",
  liveReconnecting: "Connecting…",
  tabOverview: "Overview",
  tabPeople: "People",
  tabSatellites: "Satellites",
  tabSessions: "Sessions",
  tabEngine: "Engine & Models",
  wyomingStt: "Wyoming STT",
  listening: "Listening",
  offline: "Offline",
  lastSpeaker: "Last Speaker",
  noSpeakerYet: "Waiting for next voice turn",
  enrolledVoices: "Enrolled Voices",
  peopleTotal: "people in household",
  audioPipeline: "Audio Pipeline",
  asrBoostOn: "NLU ASR Boost ON",
  asrBoostOff: "ASR Boost OFF",
  setupBannerTitle: "ONNX Voice Models Ready to Download",
  setupBannerBody: "Download Silero VAD and VoxLock v2 directly here, or upload your ReDimNet2 speaker model (.onnx) under Engine & Models.",
  downloadAvailable: "Download Available Models",
  openEngine: "Open Model Manager",
  liveFeed: "Live Signal Feed",
  liveFeedEmpty: "Speak to any Assist Satellite to see live speaker identification, VAD spans, and STT turns here.",
  noOnnxNotice: "This binary was compiled without voice-onnx (Alpine/musl build). Wyoming STT runs in passthrough mode; use the Klar NLU Docker / Add-on image for local ONNX Voice Match & VoxLock.",
  addPerson: "Add Person",
  personNamePlaceholder: "Name (e.g. Lars, Anna)",
  syncHa: "Sync HA",
  syncing: "Syncing…",
  enrollVoice: "Enroll Voice",
  samples: "samples",
  noSamples: "No voice samples yet",
  uploadWav: "Upload WAV",
  deletePerson: "Delete",
  thingsTitle: "Personal Home Assistant Entities",
  haPerson: "HA Person",
  calendar: "Calendar",
  todoList: "To-do List",
  playlist: "Media Player",
  saveChanges: "Save",
  saved: "Saved",
  satellitesEmpty: "No Assist Satellites discovered yet.",
  satellitesHint: "Configure Home Assistant URL & Token under Engine & Models to auto-discover Voice PE, Satellite1, ESPHome, and Wyoming satellites.",
  voiceMatch: "Voice Match",
  trimming: "Surgical Trimming",
  denoise: "Spectral Denoise",
  voxlockIsolation: "VoxLock Isolation",
  policyLabel: "Access Policy",
  policyAnyone: "Anyone",
  policyEnrolled: "Enrolled Only",
  policyPeople: "Selected People",
  eosLabel: "Smart EOS",
  eosInherit: "Inherit global",
  eosFast: "Fast (0.35s)",
  eosDefault: "Crisp (0.55s)",
  eosRelaxed: "Relaxed (1.15s)",
  enrollViaSat: "Enroll on Satellite",
  sessionsEmpty: "No captured voice turns yet.",
  sessionsHint: "Point your Home Assistant Assist Pipeline STT to this Klar NLU Wyoming STT port (10541) to inspect waveforms, A/B listen to VoxLock isolation, and calibrate speakers.",
  rawAudio: "Raw Mic",
  cleanAudio: "Cleaned / Isolated",
  voxlockBadge: "VoxLock v2",
  rejectedBadge: "Rejected",
  excisedOther: "other voice cut",
  assignTitle: "1-Click Speaker Calibration",
  assignPlaceholder: "Choose person…",
  assignBtn: "Add as Voice Sample",
  replayTitle: "Threshold Replay Lab",
  replayRun: "Dry-Run Replay",
  replayRecThr: "Recognition threshold",
  replayOtherThr: "Other-voice cut threshold",
  modelsTitle: "ONNX Models",
  modelsSubtitle: "Stored in /data/voice/models with SHA-256 verification and instant hot-reload.",
  installed: "Installed",
  verified: "SHA-256 verified",
  missing: "Not installed",
  download: "Download",
  downloading: "Downloading…",
  uploadOnnx: "Upload .onnx",
  remove: "Remove",
  upstreamTitle: "Upstream STT Backend",
  upstreamMode: "Protocol",
  upstreamUrl: "Base URL",
  upstreamModel: "Model ID",
  upstreamApiKey: "API Key (leave blank to keep)",
  wyomingHost: "Wyoming Host",
  wyomingPort: "Wyoming Port",
  autoAsrBoost: "Auto Klar NLU Entity ASR Boost",
  customPrompt: "Additional STT Prompt",
  haBridgeTitle: "Home Assistant Bridge",
  haUrl: "Home Assistant URL",
  haToken: "Long-Lived Access Token (blank keeps existing)",
  publishHaSensors: "Publish sensor.klar_voice_speaker & events",
  connected: "Connected",
  disconnected: "Disconnected",
  tuningTitle: "Voice Match & DSP Tuning",
  speakerModel: "Speaker Model",
  defaultLanguage: "Default Language",
  finishedSpeaking: "Smart End-of-Speech",
  takeShortAnswers: "Accept short commands & follow-up answers",
  trailingSilence: "Trailing silence pad (s)",
  logsTitle: "Voice Engine Logs",
  enrollTitle: "Guided Voice Enrollment",
  enrollBrowserTab: "Browser Mic",
  enrollSatelliteTab: "HA Satellite",
  enrollUploadTab: "WAV File",
  startRecording: "Start Recording",
  stopAndSave: "Finish & Save",
  cancel: "Cancel",
  reopenMic: "Re-open Satellite Mic",
  otherVoiceIgnored: "Background voice ignored",
  enrollmentSaved: "Voice sample saved & voiceprint updated",
  readAloudHint: "Read naturally at normal room distance. Background voices are filtered automatically.",
  browserMicUnavailableTitle: "Browser microphone requires HTTPS or localhost",
  browserMicUnavailableBody:
    "Browsers block microphone access on plain HTTP LAN URLs. Enroll directly via an HA Satellite (also gives the best acoustic match for satellites) or upload a WAV file.",
  switchToSatelliteTab: "Use HA Satellite",
  switchToUploadTab: "Upload WAV File",
  dashboardVoiceCard: "Klar Voice",
  dashboardVoiceOpen: "Open Voice Studio",
  targetSpeakerKept: "Target speaker kept",
  unknownSpeaker: "Unknown",
  passthroughTitle: "Passthrough Mode",
  loadingVoice: "Loading Klar Voice…",
  applyThresholds: "Apply to Engine",
  applyToSatellite: "Apply to Satellite",
  inheritGlobal: "Global",
  thresholdHint: "Lower accepts short/far-field commands more easily; higher enforces stricter speaker matching.",
  rejectFeedbackTitle: "Voice Guard & Authz Reject Feedback",
  rejectFeedbackVoice: "Voice Match reject",
  rejectFeedbackAuthz: "Authz / RBAC deny",
  rejectFeedbackOff: "Off",
  rejectFeedbackSound: "Sound cue",
  rejectFeedbackSpeech: "Spoken notice",
  rejectSoundUrl: "Custom reject sound URL / media_id (optional)",
  previewSound: "Preview",
  testOnSat: "Test cue",
  deletePersonConfirmTitle: "Delete person?",
  deletePersonConfirmBody: "This permanently deletes the person and all stored voice samples.",
  entriesLabel: "entries",
  recThresholdLabel: "Recognition threshold",
  otherThresholdLabel: "Other-voice threshold",
  maxSessionLabel: "Max turn length (s)",
  secretConfiguredPlaceholder: "•••••••• (saved)",
  utterancePausedHint: "Satellite paused — tap Re-open Satellite Mic to continue reading.",
  chimeCutLabel: "Wake chime cut",
  chimeCutAuto: "Auto",
  chimeCutHint: "Drops the first ms after wake to strip custom satellite wake sounds (0 ms = automatic tone detection only; skipped on follow-ups).",
  softwareAgc: "Software AGC",
};

const DE: VoiceCopy = {
  title: "Klar Voice",
  subtitle: "Sprechererkennung, VoxLock-Stimmisolation, chirurgisches Trimming & Wyoming-STT-Proxy.",
  liveConnected: "Live-Voice-Stream",
  liveReconnecting: "Verbinde…",
  tabOverview: "Übersicht",
  tabPeople: "Personen",
  tabSatellites: "Satelliten",
  tabSessions: "Sessions",
  tabEngine: "Engine & Modelle",
  wyomingStt: "Wyoming STT",
  listening: "Aktiv",
  offline: "Offline",
  lastSpeaker: "Letzter Sprecher",
  noSpeakerYet: "Warte auf nächsten Sprachbefehl",
  enrolledVoices: "Trainierte Stimmen",
  peopleTotal: "Personen im Haushalt",
  audioPipeline: "Audio-Pipeline",
  asrBoostOn: "NLU-ASR-Boost AN",
  asrBoostOff: "ASR-Boost AUS",
  setupBannerTitle: "ONNX-Sprachmodelle bereit zum Download",
  setupBannerBody: "Lade Silero VAD und VoxLock v2 direkt hier herunter oder lade dein ReDimNet2-Sprechermodell (.onnx) unter Engine & Modelle hoch.",
  downloadAvailable: "Verfügbare Modelle laden",
  openEngine: "Modell-Manager öffnen",
  liveFeed: "Live-Signal-Feed",
  liveFeedEmpty: "Sprich mit einem Assist-Satelliten, um Sprechererkennung, VAD-Segmente und STT-Turns hier live zu sehen.",
  noOnnxNotice: "Dieses Binary wurde ohne voice-onnx gebaut (Alpine/musl). Wyoming STT läuft im Passthrough-Modus; nutze das Klar-NLU Docker-/Add-on-Image für lokales ONNX Voice Match & VoxLock.",
  addPerson: "Person anlegen",
  personNamePlaceholder: "Name (z. B. Lars, Anna)",
  syncHa: "HA synchronisieren",
  syncing: "Synchronisiere…",
  enrollVoice: "Stimme trainieren",
  samples: "Proben",
  noSamples: "Noch keine Stimmproben",
  uploadWav: "WAV hochladen",
  deletePerson: "Löschen",
  thingsTitle: "Persönliche Home-Assistant-Entitäten",
  haPerson: "HA-Person",
  calendar: "Kalender",
  todoList: "Aufgabenliste",
  playlist: "Mediaplayer",
  saveChanges: "Speichern",
  saved: "Gespeichert",
  satellitesEmpty: "Noch keine Assist-Satelliten erkannt.",
  satellitesHint: "Konfiguriere Home-Assistant-URL & Token unter Engine & Modelle, um Voice PE, Satellite1, ESPHome und Wyoming-Satelliten automatisch zu erkennen.",
  voiceMatch: "Voice Match",
  trimming: "Chirurgisches Trimming",
  denoise: "Spektral-Denoise",
  voxlockIsolation: "VoxLock-Isolation",
  policyLabel: "Zugriffsregel",
  policyAnyone: "Alle",
  policyEnrolled: "Nur Trainierte",
  policyPeople: "Ausgewählte Personen",
  eosLabel: "Smart-EOS",
  eosInherit: "Global übernehmen",
  eosFast: "Schnell (0,35 s)",
  eosDefault: "Direkt (0,55 s)",
  eosRelaxed: "Entspannt (1,15 s)",
  enrollViaSat: "Über Satellit trainieren",
  sessionsEmpty: "Noch keine Sprach-Sessions aufgezeichnet.",
  sessionsHint: "Verbinde deine Home-Assistant-Assist-Pipeline als STT mit diesem Klar-NLU Wyoming-STT-Port (10541), um Wellenformen, VoxLock-A/B-Audio und Kalibrierung zu nutzen.",
  rawAudio: "Roh-Mikrofon",
  cleanAudio: "Bereinigt / Isoliert",
  voxlockBadge: "VoxLock v2",
  rejectedBadge: "Abgelehnt",
  excisedOther: "Fremdstimme entfernt",
  assignTitle: "1-Klick-Sprecher-Kalibrierung",
  assignPlaceholder: "Person wählen…",
  assignBtn: "Als Stimmprobe hinzufügen",
  replayTitle: "Schwellwert-Replay-Labor",
  replayRun: "Replay testen",
  replayRecThr: "Erkennungs-Schwellwert",
  replayOtherThr: "Fremdstimmen-Schnitt",
  modelsTitle: "ONNX-Modelle",
  modelsSubtitle: "Gespeichert in /data/voice/models mit SHA-256-Prüfung und sofortigem Hot-Reload.",
  installed: "Installiert",
  verified: "SHA-256 geprüft",
  missing: "Nicht installiert",
  download: "Herunterladen",
  downloading: "Lädt…",
  uploadOnnx: ".onnx hochladen",
  remove: "Entfernen",
  upstreamTitle: "Upstream-STT-Backend",
  upstreamMode: "Protokoll",
  upstreamUrl: "Basis-URL",
  upstreamModel: "Modell-ID",
  upstreamApiKey: "API-Key (leer lässt bestehenden Key)",
  wyomingHost: "Wyoming-Host",
  wyomingPort: "Wyoming-Port",
  autoAsrBoost: "Automatischer Klar-NLU-Entitäten-ASR-Boost",
  customPrompt: "Zusätzlicher STT-Prompt",
  haBridgeTitle: "Home-Assistant-Bridge",
  haUrl: "Home-Assistant-URL",
  haToken: "Langlebiges Zugriffstoken (leer lässt bestehendes)",
  publishHaSensors: "sensor.klar_voice_speaker & Events publizieren",
  connected: "Verbunden",
  disconnected: "Getrennt",
  tuningTitle: "Voice-Match- & DSP-Feintuning",
  speakerModel: "Sprechermodell",
  defaultLanguage: "Standardsprache",
  finishedSpeaking: "Smart End-of-Speech",
  takeShortAnswers: "Kurze Befehle & Rückfragen zulassen",
  trailingSilence: "End-Stille-Puffer (s)",
  logsTitle: "Voice-Engine-Logs",
  enrollTitle: "Geführtes Stimm-Training",
  enrollBrowserTab: "Browser-Mikrofon",
  enrollSatelliteTab: "HA-Satellit",
  enrollUploadTab: "WAV-Datei",
  startRecording: "Aufnahme starten",
  stopAndSave: "Abschließen & speichern",
  cancel: "Abbrechen",
  reopenMic: "Satelliten-Mikro erneut öffnen",
  otherVoiceIgnored: "Hintergrundstimme ignoriert",
  enrollmentSaved: "Stimmprobe gespeichert & Stimmprofil aktualisiert",
  readAloudHint: "Lies natürlich in normaler Raumlautstärke. Hintergrundstimmen werden automatisch herausgefiltert.",
  browserMicUnavailableTitle: "Browser-Mikrofon braucht HTTPS oder localhost",
  browserMicUnavailableBody:
    "Browser sperren den Mikrofonzugriff auf unverschlüsselten HTTP-LAN-Adressen. Trainiere stattdessen direkt über einen HA-Satelliten (passt akustisch ohnehin am besten) oder lade eine WAV-Datei hoch.",
  switchToSatelliteTab: "HA-Satellit nutzen",
  switchToUploadTab: "WAV-Datei hochladen",
  dashboardVoiceCard: "Klar Voice",
  dashboardVoiceOpen: "Voice Studio öffnen",
  targetSpeakerKept: "Zielsprecher behalten",
  unknownSpeaker: "Unbekannt",
  passthroughTitle: "Passthrough-Modus",
  loadingVoice: "Lade Klar Voice…",
  applyThresholds: "Für Engine übernehmen",
  applyToSatellite: "Für Satellit übernehmen",
  inheritGlobal: "Global",
  thresholdHint: "Niedriger akzeptiert kurze/entfernte Befehle leichter; höher prüft Stimmen strenger.",
  rejectFeedbackTitle: "Voice-Guard- & Authz-Ablehnungs-Feedback",
  rejectFeedbackVoice: "Voice-Match-Ablehnung",
  rejectFeedbackAuthz: "Authz- / RBAC-Sperre",
  rejectFeedbackOff: "Aus",
  rejectFeedbackSound: "Ton-Feedback",
  rejectFeedbackSpeech: "Sprachansage",
  rejectSoundUrl: "Eigene Reject-Sound-URL / media_id (optional)",
  previewSound: "Vorhören",
  testOnSat: "Ton testen",
  deletePersonConfirmTitle: "Person löschen?",
  deletePersonConfirmBody: "Die Person und alle gespeicherten Stimmproben werden unwiderruflich gelöscht.",
  entriesLabel: "Einträge",
  recThresholdLabel: "Erkennungs-Schwellwert",
  otherThresholdLabel: "Fremdstimmen-Schwellwert",
  maxSessionLabel: "Max. Turn-Länge (s)",
  secretConfiguredPlaceholder: "•••••••• (gespeichert)",
  utterancePausedHint: "Satellit pausiert — tippe auf „Satelliten-Mikro erneut öffnen“, um weiterzulesen.",
  chimeCutLabel: "Wakeword-Chime-Cut",
  chimeCutAuto: "Auto",
  chimeCutHint: "Schneidet die ersten ms nach dem Wakeword ab – ideal für freie Tater-Wake-Sounds (0 ms = nur automatische Ton-Erkennung; bei Folgefragen inaktiv).",
  softwareAgc: "Software-AGC",
};

export function voiceCopy(locale: string): VoiceCopy {
  return locale.toLowerCase().startsWith("de") ? DE : EN;
}
