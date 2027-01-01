# Home Assistant

[Deutsch](home-assistant.md) · [English](en/home-assistant.md)

Haushaltsweg: [Einstieg](getting-started.md). Fehltreffer, Token, Bundle: [Fehlerbehebung](troubleshooting.md).

Klar NLU hängt als Conversation-Entity an Assist. Das ist die **Integration**. Die **Engine**, die Sprache parst, ist getrennt: Klar-NLU-App (Add-on), das mitgelieferte Kind, das die Integration startet, oder Docker. Derselbe Parser — die App macht Assist nicht schlauer.

Unter Home Assistant OS beides installieren, wenn Assist **und** Zuordnung/Labor gebraucht werden. Nur die Integration reicht für Assist ohne App-UI. Nur die App koppelt Assist nicht.

V2 spricht nur `POST /api/v2/parse`. Integration und Engine im selben Release aktualisieren; ein gemischtes Paar schlägt fehl. Jede kompilierte Assist-Locale nutzt denselben Engine-Weg und ist gestuft (Referenz / Beta / experimentell); Assist pinnt pro Request ein Pack.

## Integration

[![Open your Home Assistant instance and open a repository inside the Home Assistant Community Store.](https://my.home-assistant.io/badges/hacs_repository.svg)](https://my.home-assistant.io/redirect/hacs_repository/?owner=FABBricate-IT-Solutions&repository=klar-ha-nlu&category=integration)

1. Badge klicken, oder Einstellungen → Marketplace → Über Link hinzufügen → `https://github.com/FABBricate-IT-Solutions/klar-ha-nlu` → Kategorie **Integration**. Ein eigenes Repository braucht eine GitHub-Verbindung. Vor 2026.11 liegt dieselbe URL unter HACS → Integrationen → ⋮ → Benutzerdefinierte Repositories. Eine bestehende HACS-Installation zieht beim ersten Start von 2026.11 mit.
2. **Klar NLU** herunterladen und Home Assistant neu starten.
3. [![Open your Home Assistant instance and start setting up a new integration.](https://my.home-assistant.io/badges/config_flow_start.svg)](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu)  
   oder Einstellungen → Geräte & Dienste → Integration hinzufügen → **Klar NLU**.
4. Mit laufender App **Klar-NLU-App oder Docker verwenden**. Ohne App **Mitgelieferte Engine starten (ohne App)** (braucht ein GitHub Release mit Linux-Tarballs).
5. Mitgelieferte Engine: **Release-Kanal** = Stable (CalVer) oder Staging (neuestes GitHub-Prerelease). Später unter Konfigurieren änderbar.

Zum Installieren von Hand `custom_components/klar_nlu` nach `<config>/custom_components/klar_nlu` kopieren und neu starten.

Nur eine Instanz. Die URL bleibt im ersten Schritt. Stimme und Engine-LLM liegen in der Klar-Operator-UI.

## Assist-Pipeline

Einstellungen → Sprachassistenten → Pipeline bearbeiten:

- **Conversation-Engine:** `Klar` (`conversation.klar_nlu`)
- **Sprache-zu-Text (STT):** **Klar Voice** (`stt.klar_voice` über Wyoming-Port `10541` — mit Sprechererkennung, VoxLock, eingebautem ONNX Whisper/Parakeet/Cohere, spekulativem Live-Streaming-STT oder HA-STT-Forwarding) — oder eine beliebige eigene STT-Engine
- **Text-zu-Sprache (TTS):** **Klar Voice TTS** (`tts.klar_nlu_klar_voice_tts` — natives Zero-FFmpeg-Clause-Streaming über Rust-Engine mit Kokoro ONNX, Piper ONNX, PicoTTS, NeuTTS-Mini, MingTTS, QwenTTS, Supertonic 3 & PocketTTS) oder Wyoming TTS (`10542`) — oder eine beliebige eigene TTS-Engine

Nicht den LLM-Agenten direkt als Engine wählen. Sonst umgeht Assist Klar und das LLM darf Geräte anfassen.

### Klar Voice, Turbo-Preset, MCP & AI Task

- **Turbo-Preset (1-Klick):** Unter Einstellungen → **Klar Voice** → **⚡ Turbo-Preset** (`POST /api/v2/voice/presets/turbo`) aktiviert `0,14 s` Turbo-EOS, spekulatives Live-Streaming-STT (`~21–38 ms`), Streaming-TTS (`~20–55 ms` TTFB) und vorgewärmten `<1 ms` LRU-Antwortcache.
- **Mein Profil & Satelliten-LED:** Unter **Stimme → Mein Profil** wählt jede Person Farbe, persönlichen Satelliten-LED-Effekt, Persönlichkeit, Extra-Prompt, bevorzugte TTS-Stimme und HA-Verknüpfungen (Kalender, Aufgaben, Playlist).
- **RBAC Zugriff & Rollen:** Unter Einstellungen → **Zugriff & Rollen** lassen sich Rollen, Gruppen (auch für Satelliten-Policies), Raum-Scopes und Zeitpläne verwalten.
- **Native Home-Assistant-MCP- & AI-Task-Entitäten:** Die Integration registriert `ai_task.klar_nlu_ki_aufgabe` (inkl. `EVALUATE` via `/api/v2/llm/evaluate`) sowie den nativen HA-MCP-Server unter `/api/mcp/klar_nlu` (`klar_status`, `klar_parse`, `klar_tts_voices`, `klar_recent_conversations`, u. a.).

Feature-Arbeit und RC-Tests laufen über den Git-Branch **`staging`** → Prerelease-Tag → HA-Release-Kanal **Staging** (siehe [Releases](releases.md#staging-release-candidates)). Stabil erst nach Eval: `staging` → `main`.

## ASR-Boost (Whisper)

Klar liefert eine kompakte, mehrstufige Bias-Liste aus schwierigen Haushaltsnamen, gelernten STT-Trainer-Regeln, Personennamen und optional vollem Befehls-Boost (`GET /api/v2/speech/asr_boost`). **Klar Voice** injiziert den Boost automatisch in lokales ONNX-STT (`Whisper` / `Cohere`) und `audio.cpp`. Für externes [wyoming-faster-whisper](https://github.com/rhasspy/wyoming-faster-whisper) schreibt die Integration ihn zusätzlich nach `config/klar_nlu_asr_boost.txt` und per Service:

```yaml
service: klar_nlu.export_asr_boost
data:
  language: de
  max_tokens: 200
  # path: klar_nlu_asr_boost.txt   # optional, relativ zu config/
```

In [wyoming-faster-whisper](https://github.com/rhasspy/wyoming-faster-whisper) den Prompt setzen, z. B.:

```text
--initial-prompt "$(cat /path/to/klar_nlu_asr_boost.txt)"
```

oder den Dateiinhalt in die Add-on-Config kopieren. Wenn Klar die exposed Namen schon synct, **kein** volles `--hass-token`-Budget zusätzlich — sonst doppelt und knappes Whisper-Budget.

**Distil-Warnung:** Distil-Whisper-Checkpoints mit `--initial-prompt` nicht betreiben (wyoming-faster-whisper warnt ausdrücklich). Standard: `large-v3-turbo` / non-distil.

## Speech-Pipeline (Status)

| Baustein | Stand |
|----------|-------|
| Satzweises Streaming-TTS / TTFA | **Aktiv** — `async_add_delta_content_stream` → natives `KlarVoiceTTSEntity.async_stream_tts_audio` → `POST /api/v2/voice/tts/stream` (Zero-FFmpeg 16 kHz WAV) & Wyoming `synthesize-start/chunk/stop`. |
| TTS-Antwortcache (LRU) | **Aktiv** — Pure-Rust In-Memory-LRU-Cache (`<1 ms` TTFB) inkl. Hintergrund-Vorwärmung im Turbo-Preset. |
| `POST /api/v2/speech/render` | **Aktiv** — einzige Post-Execute-Sprachquelle; fehlende Route fällt geschlossen fehl. |

## LLM-Fallback

Einstellungen → Klar-Operator-UI → **LLM**. Assist-Chat nutzt diesen Engine-Endpoint, keinen leftover Home-Assistant-Conversation-Agenten.

Es gibt keine Nutzer-Phrase wie „Frag das LLM“. Ist ein Fallback-Agent gesetzt, gehen unhandled Sätze (Reject oder leere Intents) an diesen Agenten in der Assist-Sprache. Refine ändert nur den Ton einer schon gesprochenen NLU-Zeile.

Ablauf:

1. Klar parst.
2. Haus-Intents werden über `intent.async_handle` ausgeführt.
3. Rückfragen (`clarify`) bleiben bei Klar.
4. Keine Intents, einschließlich Reject → Weiterleitung an den gewählten Agenten. NLU-RAG ist nicht nötig.
5. Klar selbst und ein unerreichbarer Motor lösen keinen Fallback aus.

Chat-Fallback nutzt das Klar-Engine-LLM. **Assist-Werkzeuge beim Chat** ist standardmäßig aus. Ist sie an, darf das Modell nach dem Klar-Parse Home-Assistant-Assist-Werkzeuge mit den Namen von Core nutzen (2026.9-Präfixe wie `intent__HassTurnOn`). Gerätebefehle laufen zuerst durch Klar-Parse.

## Nachrichten

„Was gibt es für Neuigkeiten?“, „aktuelle Nachrichten“, „was gibt’s Neues“, „what’s new“, „morning briefing“. Ein Thema geht mit: „Sportnachrichten“, „Nachrichten über Sport“. Danach „mehr zur ersten Meldung“ oder „erzähl mehr“; Abschluss mit „das reicht“, „nein“ oder „danke“. Ohne LLM liest Klar die Titel auch bei der Nachfrage noch einmal vor.

**Standard aus:** `news_briefing` muss in den Engine-Settings an sein (`PATCH /api/settings` mit `{"news_briefing": true}`), sonst bietet der Chat `klar.news` nicht an. Wikipedia/Wikidata (`web_lookup`) ist ebenfalls standardmäßig aus; ohne das Flag gibt es kein `klar.lookup`. Parse selbst lädt diese Daten nicht.

Voraussetzung: Engine-LLM unter Einstellungen → LLM. Sonst liest Klar die Titel selbst vor. Leere Quellen bleiben eine knappe Auskunft, ohne erfundene Meldungen.

Eigene Feeds: Einstellungen, Feld **Nachrichten-Feeds** (`news_feeds`). Eine `http`- oder `https`-URL pro Sprache, zum Beispiel `de=https://…`. Leer heißt Tagesschau, BBC oder NHK — aber nur wenn `news_briefing` an ist. Ein Eintrag ersetzt nur den Feed dieser Sprache.

Feedreader: vorhandene Home-Assistant-Feeds kommen dazu, nichts extra einrichten.

Die Suche springt ein, wenn das Thema keinen Bereichs-Feed hat. Bereichs-Feeds gibt es für Sport, Politik, Wirtschaft, Kultur und Wissenschaft.

## Persönlichkeit

Klar-Operator-UI → Einstellungen → **Stimme**, oder die Select-Entity **Persönlichkeit** am Klar-Gerät (schreibt die Engine).

Die Auswahl liegt in den Engine-Settings (`GET`/`POST /api/settings`), nicht im Home-Assistant-Optionsformular. Assist liest den Engine-Cache pro Turn und fällt nur auf übrige Integrationsoptionen zurück, wenn der Cache leer ist. Die Persönlichkeit zu ändern startet die Engine nicht neu.

| Id | Stimme |
|----|--------|
| `default` | schlicht, freundlich |
| `jarvis` | präzise, elegant |
| `butler` | höflicher Butler, gewählt und diskret |
| `locker` | kumpelhaft, locker |
| `fuersorglich` | warm, beruhigend |
| `party` | euphorisch, feiernd |
| `grantig` | knurrig, widerwillig |
| `sarkastisch` | trocken sarkastisch |
| `pirat` | piratenhaft, verständlich |
| `hippie` | entspannt, weich |
| `gollum` | knisternd, verständlich |

Mit LLM-Refine steckt die Stimme im Satz — nicht in einem Stempel wie „Sehr wohl“. Ohne Refine rotiert eine kurze gesprochene Variante (manchmal gar keine Formel). Der Fallback ist kein fester Stempel. Refine folgt der Sprache der Input-Zeile, nicht stillschweigend Deutsch.

## LLM-Verfeinerung

Standardmäßig aus. Klar-Operator-UI → Einstellungen:

1. LLM-Endpoint setzen (OpenAI-kompatibel, lokales Gemma reicht).
2. **LLM-Verfeinerung** einschalten.
3. Assist-Pipeline: Conversation-Engine = **Klar NLU**.
4. **Assist-Werkzeuge beim Chat** aus lassen, außer Core-Assist-Werkzeuge sollen im Engine-Chat-Fallback verfügbar sein.

Ablauf nach einem Hausbefehl:

1. Klar parst, HA führt die Intents aus.
2. Das Fallback-LLM formuliert die fertige NLU-Antwort in der gewählten Persönlichkeit um — ein oder zwei gesprochene Sätze, nach Steuerung und nach Statusabfrage (kein Smalltalk, kein News-Briefing, keine Rückfrage).
3. Die Umformulierung bleibt stehen. Klar klebt keine Formel mehr davor oder dahinter.
4. Schlägt Refine fehl, bleibt die kurze Fallback-Formel.

Der Prompt ist pro Persönlichkeit (Stimme plus Few-Shots) und ist die **System**-Nachricht. **Extra-Prompt** unter Einstellungen ist eine optionale **User**-Hausregel — sie ersetzt die Pack-Stimme nicht.

Die Sicherheit bleibt bei Klar, nicht beim Modell:

- keine Gerätesteuerung, keine Home-Assistant-Werkzeuge
- Räume, Namen, an/aus/offen/zu bleiben
- Ziffern bleiben Ziffern (`21` bleibt `21`, nicht einundzwanzig)
- keine erfundenen Zahlen (Temperatur ohne Wert bleibt ohne Wert)
- Intent-Namen wie `HassSetPosition` werden verworfen

Bei OpenAI-kompatiblen Agenten schickt Klar `chat_template_kwargs.enable_thinking=false`, damit Gemma 4 nicht die ganze Runde im Thought-Kanal verbringt. Prompt-Text schaltet Thinking nicht aus. Fehlt ein direkter Chat-Client, fällt Klar auf `conversation.async_converse` zurück und behält die NLU-Antwort nur, wenn der Rewrite fehlschlägt.

## Engine starten

Nur **einen** Host. Ein Reload der Integration auf die App-URL beendet das mitgelieferte Kind.

**Home Assistant OS (empfohlen):** Integration **plus** App. Die App ist Engine-Host und Zuordnung/Labor (Seitenleiste **Klar NLU**).

[![Open your Home Assistant instance and show the add add-on repository dialog with a specific repository URL pre-filled.](https://my.home-assistant.io/badges/supervisor_add_addon_repository.svg)](https://my.home-assistant.io/redirect/supervisor_add_addon_repository/?repository_url=https%3A%2F%2Fgithub.com%2FFABBricate-IT-Solutions%2Fklar-ha-nlu)

`https://github.com/FABBricate-IT-Solutions/klar-ha-nlu` als App-Repository hinzufügen, **Klar NLU** oder **Klar NLU (Staging)** installieren und starten, in der Integration **Klar-NLU-App oder Docker verwenden** (`http://klar-nlu:10520`).

**Mitgeliefert (keine App):** Integration → **Mitgelieferte Engine starten (ohne App)**. Lädt das GitHub-Release nach `/config/klar_nlu/`. Assist funktioniert. Zuordnung/Labor binden `127.0.0.1` in Core, ein Handy kommt nicht ran. Lovelace **Klar** ist nur der letzte Assist-Zug.

**Engine vs Kanal:** zwei Schalter. Einstellungen → Geräte & Dienste → Klar NLU → Konfigurieren → **Engine** wechselt App und mitgelieferte Engine (jederzeit). **Release-Kanal** wählt Stable oder Staging für genau diesen Host: App zeigt auf das Add-on, mitgelieferte Engine lädt das GitHub-Release. Eine eigene URL bleibt unverändert. Die mitgelieferte Engine legt einen Seitenleisteneintrag **Klar engine** an. Er steht nicht unter Einstellungen → Apps. Nach dem Wechsel lädt die Integration neu. Nicht in `.storage` umbiegen.

Supervisor liest das Add-on-Repo von `main`. **Klar NLU (Staging)** erscheint im Store erst, wenn `addon-staging/` dort liegt. Nach einem Merge auf `staging` die Staging-App neu bauen (Version bleibt `staging`).

**Docker:**

```bash
docker run --rm --network host \
  -v /pfad/zur/homeassistant/config:/config:ro \
  -v /pfad/zu/klar-data:/data \
  ghcr.io/fabbricate-it-solutions/klar-nlu:2027.1.1
```

CalVer der Engine verwenden (`Cargo.toml` / GitHub-Release), kein altes `0.1.x`-Tag. Schreibbares `/data` mounten, damit das Overlay die Kalibrierung über Neustarts behält. Für einen Release Candidate: `ghcr.io/fabbricate-it-solutions/klar-nlu:staging`.

Integrations-URL: `http://127.0.0.1:10520`. Aus dem Quellcode: `docker build -t klar-nlu .` (Root-Dockerfile).

**Cargo:**

```bash
cargo run --release -- --config-dir /config
```

Die Engine kann `.storage/core.entity_registry`, `core.device_registry`, `core.area_registry`, `core.floor_registry`, `core.label_registry` und die Assist-Expose-Liste lesen. Das ist der Fallback für Wyoming-only oder wenn die Integration die Engine nicht anstößt. Aliase, Areas, Etagen und Assist-Freigabe in HA pflegen — Klar hat keine zweite Gerätedatenbank.

## Registry-Sync (HA ist Quelle)

Die Integration ist der offizielle Sync-Pfad. Nach dem Setup und bei Registry-/Expose-Änderungen (`entity`, `device`, `area`, `floor`, `label`, `exposed_entities`) schickt sie einen versionierten Snapshot an `POST /api/v2/home`.

```json
{
  "schema_version": "1",
  "entities": [
    {
      "entity_id": "light.living",
      "name": "Wohnzimmer Decke",
      "original_name": "Ceiling",
      "has_entity_name": true,
      "area_id": "living",
      "device_id": "dev1",
      "platform": "hue",
      "aliases": ["decke"],
      "labels": ["Licht"],
      "disabled": false
    }
  ],
  "devices": [{"id": "dev1", "name": "Hue", "name_by_user": null, "area_id": "living"}],
  "areas": [{"id": "living", "name": "Wohnzimmer", "aliases": ["wohnzimmer"], "floor_id": "upper"}],
  "floors": [{"floor_id": "upper", "name": "Obergeschoss", "aliases": ["upstairs"], "level": 1}],
  "labels": [{"label_id": "lbl_1", "name": "Licht"}],
  "assist": ["light.living"]
}
```

Eine Entity kann zusätzlich `"device_class"` tragen (die Klasse des Nutzers, sonst die der Integration; ohne Klasse fehlt das Feld). Klar fragt nach, bevor es ein Cover der Klasse `garage`, `gate` oder `door` bewegt, egal in welche Richtung; ein Cover ohne Klasse wird nach seinem Namen beurteilt.

`schema_version` muss `"1"` sein. Der Home-Sync-Endpunkt akzeptiert höchstens **8 MiB (8.388.608 Bytes)** JSON einschließlich aller Entity-, Device-, Area-, Etagen-, Label- und Assist-Expose-Daten. Nur dieser Endpunkt erhält das größere Body-Budget; normale JSON-Routen wie Parse/Settings/Custom behalten ihr 16-KiB-Limit. Die Berechtigung wird vor dem Lesen des Home-Sync-Bodys geprüft. Die Engine prüft den Snapshot an der API-Grenze: unbekannte Felder und ungültige JSON-Feldtypen mit `422`, ungültige JSON-Syntax, leere IDs, Steuerzeichen und Schema-Versionsfehler mit `400`, zu große Bodies oder Listen mit `413`. Keiner dieser Fälle stürzt den Prozess ab. Caps: 4096 Entities, 2048 Devices, 256 Areas, 64 Etagen, 256 Labels, 4096 Assist-IDs, 32 Aliase je Eintrag. `assist: null` bedeutet keine Expose-Filterung; ein Array begrenzt die sichtbaren IDs. Byte- und Listenlimits gelten unabhängig voneinander, auch für Chunked-Requests. Abgelehnte Requests ändern weder den zuletzt akzeptierten Graph noch den Live-Sync-Status. Die Integration sendet weiterhin alle aktivierten Entities; eine Begrenzung auf Assist-freigegebene oder steuerbare Entities ist keine Größenlösung.

Nach einem gültigen Push ist HA die laufende Quelle. Die `.storage`-Dateiüberwachung überschreibt diesen Live-Graph nicht mehr. Overlay-Kalibrierung (Aliase, manuelle Areas, Preferred, Infra) wird weiterhin darübergelegt.

## Registry, Overlay und Reload

Klar baut einen effektiven Home-Graph:

1. Live-Snapshot von der Integration (`POST /api/v2/home`), sobald vorhanden.
2. Sonst HA-Registries aus `--config-dir` lesen: Entities, Devices, Areas, Floors, Labels und Expose-Liste.
3. Fehlen die Registries, die eingebaute Musterwohnung nutzen.
4. Overlay aus `--config-dir` anwenden.
5. Wenn `--data-dir` existiert und von `--config-dir` abweicht, Overlay aus `--data-dir` darüber anwenden.

Das Overlay enthält Kalibrierung aus der Klar-UI: Aliase, manuelle Areas, bevorzugte Geräte, Infrastruktur-Filter, Timer-Hinweise, Settings und Custom Sentences. Im Add-on ist `/config` read-only gedacht und `/data` beschreibbar; bei Cargo/Docker kann beides auf dasselbe Verzeichnis zeigen.

Ohne Live-Sync beobachtet Klar die HA-Registry-Dateien und lädt den Home-Graph bei Änderungen neu. Settings und Custom Sentences werden dabei aus den Overlays erneut übernommen. Änderungen über die Klar-UI werden sofort gespeichert und auf den laufenden `HomeStore` angewendet.

## Zugriff und Token

Loopback darf lesen und schreiben. Das Supervisor-Netz darf lesen; Schreibzugriffe von dort oder aus dem LAN brauchen einen Token. Setze ihn mit `--token`, `KLAR_TOKEN` oder `--token-file`.

```bash
cargo run --release -- --config-dir /config --data-dir /data --token-file /data/klar.token
```

HTTP akzeptiert den Token als `x-klar-token` oder `Authorization: Bearer ...`. Wyoming ist auf Loopback und Supervisor-Netz begrenzt.

## Intents

Die Integration führt nur `decision.type == execute` aus. Confirm, Clarify und Reject lösen keine Services aus. Ein Execute-Plan läuft in Planreihenfolge über `intent.async_handle`. Jeder Schritt liefert success oder error; Teilfehler sind ein eigenes Ergebnis (Sprache plus strukturierte Fehler), kein stilles Gesamterfolg. Direkte Service-Calls gibt es nur, wo HA keinen nativen Intent hat (Music Assistant, Relativlautstärke, Mute). Custom Sentences in Klar NLU (`/api/custom`) können auf dieselben oder eigene Intent-Namen zeigen; eigene Namen brauchen einen Handler in HA.

## Etagen- und Raumstatus

`Wie ist der Status der Wohnung` bleibt **ein** `HassGetState` mit `floor` — Klar zerlegt das nicht in acht Raum-Intents (das würde Confirm auslösen). Die Integration sammelt die Areas auf der Etage und spricht fest: Raum, dann jedes Licht und jede Steckdose mit Namen, Anwesenheit, Temperatur, Lux, dann die übrigen Geräte mit Namen. Switches ohne `device_class: outlet` und Climate zählen zu den benannten Geräten, nicht als anonyme Steckdose oder nur als Gradzahl. Derselbe Klauselbau gilt für `Status vom Wohnzimmer`. Alle Assist-Sprachpakete nutzen dieselbe Reihenfolge; eine leere Etage oder ein leerer Raum sagt lokalisiert „Keine Geräte“, nicht den gemischten HA-Kurzbericht. Technik ohne Floor bleibt draußen.

## Medien und Music Assistant

Pause, weiter, zurück, stumm und Lautstärke nutzen den genannten `media_player` oder den im Raum. Der Player muss für Assist freigegeben sein und ein Music-Assistant-Player oder mit einem Musik-Tag versehen. Fehlt der Player, ist das Setup — nicht das Lexikon.

| Satz | Hinweis |
|------|---------|
| Wohnzimmer Fernseher pausieren | Native Media-Pause |
| Spiel Queen | Suche auf einem Music-Assistant-Player |
| Play the playlist Chill in the living room | Playlist-Klasse und Raum bleiben |
| Musik an | Setzt den MA-Player fort, nicht ein Script-Alias „musik“ |

Klar NLU erfindet keine Bibliothek. Nicht erreichbare Player werden übersprungen. Siehe [Einstieg](getting-started.md) und [Fehlerbehebung](troubleshooting.md).
