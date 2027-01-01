# Einstieg

[Deutsch](getting-started.md) · [English](en/getting-started.md)

Haushaltsweg: Teile unten installieren → Geräte freigeben → Assist-Pipeline → fünf Sätze → Zuordnung, wenn etwas fehlt.

Jede kompilierte Assist-Locale nutzt denselben Engine-Weg; Qualität ist gestuft (Referenz / Beta / experimentell). Deutsch und Englisch sind die üblichen Beispiele. Siehe [Sprachen](languages.md).

Nur V2: Engine und Home-Assistant-Integration dieselbe CalVer. HTTP-Parse ist `POST /api/v2/parse`.

## Integration vs App

Klar kommt in zwei Teilen. Sie machen unterschiedliche Jobs. Beides zu installieren macht das Parsen **nicht** genauer.

| Teil | Rolle | Braucht ihr das? |
|------|-------|------------------|
| **Integration** | Conversation-Agent für Assist. Räume und Geräte synchronisieren, Intents ausführen. | Ja, wenn Assist Klar nutzen soll. |
| **App (Add-on)** | NLU-Engine im eigenen Container. Operator-Konsole (Settings, Haus, Labor, Regeln) in der Seitenleiste **Klar NLU**. | Home Assistant OS, wenn ihr diese UI wollt. |
| **Mitgelieferte Engine** | Die Integration lädt das GitHub-Release und startet dieselbe Engine in Core auf `127.0.0.1:10520`. | Wenn keine App da ist. |

Nur **einen** Engine-Host. App und mitgelieferte Engine nicht gleichzeitig.

Lovelace **Klar** ist der letzte Assist-Zug (`klar-home-card`). Die Operator-Konsole ist die App-UI (**Klar NLU**): Settings, Haus, Labor und Regeln — nicht diese Karte.

## 1. Klar NLU installieren

### Home Assistant OS — beides (empfohlen)

[![Open your Home Assistant instance and open a repository inside the Home Assistant Community Store.](https://my.home-assistant.io/badges/hacs_repository.svg)](https://my.home-assistant.io/redirect/hacs_repository/?owner=FABBricate-IT-Solutions&repository=klar-ha-nlu&category=integration)

1. Einstellungen → Marketplace → Über Link hinzufügen → `https://github.com/FABBricate-IT-Solutions/klar-ha-nlu` → **Integration**. Ein eigenes Repository braucht eine GitHub-Verbindung. Vor 2026.11 liegt dieselbe URL unter HACS → Integrationen → ⋮ → Benutzerdefinierte Repositories. **Klar NLU** herunterladen und Home Assistant neu starten. Eine bestehende HACS-Installation zieht beim ersten Start von 2026.11 mit.
2. [App-Repository hinzufügen](https://my.home-assistant.io/redirect/supervisor_add_addon_repository/?repository_url=https%3A%2F%2Fgithub.com%2FFABBricate-IT-Solutions%2Fklar-ha-nlu), **Klar NLU** installieren (nicht **Klar NLU (Staging)**) und starten. Staging ist eine zweite App für Release-Kandidaten. Ein Neustart startet die App; er installiert keine zweite Kopie. Details: [App-Doku](../addon/DOCS.md).
3. Auf der App-Seite **In der Seitenleiste anzeigen** einschalten. Dieser Eintrag ist die App und bleibt unter Einstellungen → Apps gelistet.
4. [Integration hinzufügen](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu) und **Klar-NLU-App oder Docker verwenden** wählen. URL: `http://klar-nlu:10520`. Steht die App schon in der Seitenleiste, schlägt das Formular das vor. Die mitgelieferte Engine nicht zusätzlich starten.
5. Integration hinzufügen und **Klar-NLU-App oder Docker verwenden** wählen. Bei einer frischen App erzeugt Klar ein Schreib-Token und die Integration holt es — für den ersten Assist-Befehl kein manuelles Einfügen. Token nur für LAN-Clients außerhalb von Home Assistant eintragen.

**Klar engine** in der Seitenleiste ist die mitgelieferte Engine in Home Assistant. Das ist keine App und erscheint nicht unter Einstellungen → Apps. Lässt sich Klar nach dem Entfernen der App noch aus der Seitenleiste öffnen, ist das dieses Panel. **Klar NLU** unter Apps neu installieren und die Integration auf die App stellen.

### Ohne Supervisor — nur Integration

Dieselben Marketplace-Schritte, dann [Integration hinzufügen](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu) und **Mitgelieferte Engine starten (ohne App)** behalten. Assist funktioniert. Settings und Labor sind nicht in der Seitenleiste (die Engine bindet Loopback in Core).

Docker statt mitgeliefert: Image starten, dann **Klar-NLU-App oder Docker verwenden** mit `http://127.0.0.1:10520`. Siehe [Home Assistant](home-assistant.md).

## 2. Entitäten für Assist freigeben

Klar steuert standardmäßig nur, was Assist sehen darf. Einstellungen → Sprachassistenten → **Freigeben**.

Licht, Cover, Klima, Schlösser, Lüfter, Mediaplayer, Timer, Listen und Szenen einschalten, mit denen ihr sprechen wollt. Versteckte Sensoren und Infrastruktur aus lassen.

Sagt Assist, das Gerät fehle, ist es meist nicht freigegeben — kein Sprachproblem. Details: [Fehlerbehebung](troubleshooting.md).

## 3. Assist-Pipeline

Einstellungen → Sprachassistenten → Pipeline bearbeiten:

- **Conversation-Agent:** `Klar` (`conversation.klar_nlu`)
- **Sprache-zu-Text (STT):** `klar-voice` (`stt.klar_voice` über Wyoming-Port `10541` — eingebaute lokale ONNX-Modelle Whisper/Parakeet/Cohere, Live-Streaming-GPU oder Weiterleitung an jeden HA-STT-Dienst) oder beliebiges eigenes STT.
- **Text-zu-Sprache (TTS):** `Klar Voice TTS` (`tts.klar_nlu_klar_voice_tts` — eingebautes Kokoro/Piper ONNX, PicoTTS, NeuTTS-Mini, MingTTS, QwenTTS, Supertonic & PocketTTS mit Zero-FFmpeg-Streaming) oder beliebiges eigenes TTS.

**Freigeben** listet Assistenten, keine Conversation-Agents. Klar fügt keine Spalte hinzu. Sichtbar sind Assist und, falls installiert, Alexa. Geräte für **Assist** freigeben. Alexa ist ein anderer Assistent. Danach die Assist-Pipeline bearbeiten und den Conversation-Agent auf Klar stellen.

## Sprachsatellit

Ein Voice-PE-, Satellite1- oder 3rd-Reality-Assist-Satellit ist Mikrofon und Lautsprecher.

- Wakeword: läuft direkt auf dem Satelliten (z. B. **Okay Nabu**, **Hey Jarvis**, **Hey Mycroft**). Erst das Wakeword, dann der Satz. Klar entfernt den Satelliten-Wakeword-Chime automatisch.
- Die Pipeline dieses Satelliten nutzt den Conversation-Agent **Klar**, optional kombiniert mit **Klar Voice** (`stt.klar_voice`) für Sprechererkennung, VoxLock, LED-Personenfarbe & Turbo-Preset sowie **Klar Voice TTS** (`tts.klar_nlu_klar_voice_tts`) für Streaming-Sprachausgabe.

Nicht den LLM-Agenten als Engine wählen. Sonst umgeht Assist Klar und das Modell darf Geräte anfassen.

Lokal mit Faster Whisper: Klar exportiert eine Bias-Liste (`klar_nlu.export_asr_boost` → `config/klar_nlu_asr_boost.txt`) für `--initial-prompt`. Details und Distil-Warnung: [Home Assistant — ASR-Boost](home-assistant.md#asr-boost-whisper). RC-Tests über Release-Kanal **Staging** ([Releases](releases.md#staging-release-candidates)).

Die Integration registriert die Lovelace-Karte **Klar home** (`klar-home-card`) und legt beim ersten Start eine **Klar**-Seitenleiste an, damit der letzte Assist-Zug ohne Kartensuche sichtbar ist. Das ist nicht die Operator-Konsole. Die Operator-UI der mitgelieferten Engine heißt in der Seitenleiste **Klar engine**.

Das Klar-Gerät hat acht Entitäten. Die mit dem Stern ist der Conversation-Agent **Klar NLU**. Steht dort Deaktiviert, aktivieren — Assist bietet einen deaktivierten Agenten nicht an. Die vier Sensoren zum letzten Zug sind diagnostisch. **Persönlichkeit** ist die Stimme. Die Glocke unter Konfiguration ist **Kurze Bestätigung**. Aus lassen. An spielt bei einem einzelnen erfolgreichen Licht- oder Schalter-An/Aus einen kurzen Ton statt einer gesprochenen Antwort.

## 4. Fünf Sätze

Nach dem Speichern der Pipeline Assist nutzen. Unter Home Assistant OS hat die App-Seitenleiste **Klar NLU** auch **Labor**.

| Sagen | Erwartung |
|-------|-----------|
| Licht im Wohnzimmer an | Wohnzimmerlicht an |
| Garagentor auf 40 % | Cover-Position 40 % |
| mach das Licht aus und die Heizung auf 21 | Zwei Schritte: Licht aus, Klima 21 |
| Wohnzimmer Fernseher pausieren | Media-Pause auf dem Player |
| Spiel Queen | Music-Assistant-Suche auf einem Musik-Player |
| Wie warm ist es draußen? | Outdoor-`weather.*` (kein Thermostat) |
| Was steht morgen im Kalender? | Kalenderliste für morgen |
| Was gibt es für Neuigkeiten? | Kurze Übersicht ([Nachrichten](home-assistant.md#nachrichten)) |

Englisch läuft in derselben Pipeline: `Turn on the living room light`, `Play Queen`.

Player im Raum? Den Raum mitnennen (`Play the playlist Chill in the living room` / Playlist plus Raum). Klar erfindet keine Playlists oder Interpreten, die Music Assistant nicht auflösen kann. Sagt Assist Fertig, aber es läuft nichts, hat Music Assistant keinen passenden Treffer gelandet — klareren Titel nennen oder den MASS-Player im Raum prüfen.

Temperaturen in °F: App → **Settings → Einheitensystem → imperial** (HA-Werte werden umgerechnet).

## 5. Haus → Zuordnung

Unter Home Assistant OS die Seitenleiste **Klar NLU** öffnen (die App, nicht Lovelace **Klar**). **Haus → Zuordnung**. Stimme, Sprachen und das LLM liegen unter **Settings**.

Fragt Assist „welche Lampe?“ oder verpasst einen Spitznamen, dort einen Alias setzen oder einen Raumvorschlag übernehmen. Das Overlay liegt über den Home-Assistant-Namen — HA bleibt die Gerätedatenbank.

Ohne App ist Zuordnung die Engine-UI auf `http://127.0.0.1:10520` in Core, die ein Handy nicht erreicht. Aliase können weiterhin als Entitäts-Aliase in Home Assistant gesetzt werden.

## Weiter

- [Fehlerbehebung und Datenschutz](troubleshooting.md) — Expose-Filter, Token, Support-Bundle
- [Home Assistant](home-assistant.md) — Persönlichkeiten, LLM-Verfeinerung, App, Docker, Registry-Sync
- [API](api.md) — `POST /api/v2/parse` und die Operator-UI
