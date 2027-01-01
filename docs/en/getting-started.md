# Getting started

[Deutsch](../getting-started.md) · [English](getting-started.md)

Household path: install the pieces below → expose devices → Assist pipeline → try five phrases → Mapping if something misses.

Every compiled Assist locale uses the same engine path; quality is tiered (reference / beta / experimental). German and English are the usual examples. See [languages](languages.md).

V2 only: the engine and the Home Assistant integration must be the same CalVer. HTTP parse is `POST /api/v2/parse`.

## Integration vs App

Klar ships two pieces. They do different jobs. Installing both does **not** make parsing more accurate.

| Piece | Role | Need it? |
|-------|------|----------|
| **Integration** | Conversation agent for Assist. Syncs rooms and devices, runs intents. | Yes, if Assist should use Klar. |
| **App (add-on)** | Runs the NLU engine in its own container. Operator console (Settings, House, Lab, Rules) in sidebar **Klar NLU**. | Home Assistant OS, if you want that UI. |
| **Bundled engine** | The integration downloads the GitHub Release and starts the same engine inside Core on `127.0.0.1:10520`. | When there is no App. |

Pick **one** host for the engine. Do not run the App and the bundled engine at the same time.

Lovelace **Klar** is the last Assist turn (`klar-home-card`). The operator console is the App UI (**Klar NLU**): Settings, House, Lab, and Rules — not that card.

## 1. Install Klar NLU

### Home Assistant OS — both (recommended)

[![Open your Home Assistant instance and open a repository inside the Home Assistant Community Store.](https://my.home-assistant.io/badges/hacs_repository.svg)](https://my.home-assistant.io/redirect/hacs_repository/?owner=FABBricate-IT-Solutions&repository=klar-ha-nlu&category=integration)

1. Settings → Marketplace → Add from link → `https://github.com/FABBricate-IT-Solutions/klar-ha-nlu` → **Integration**. A custom repository needs a GitHub connection. Before 2026.11 the same URL is HACS → Integrations → ⋮ → Custom repositories. Download **Klar NLU** and restart Home Assistant. An existing HACS install moves over on the first start of 2026.11.
2. [Add the App repository](https://my.home-assistant.io/redirect/supervisor_add_addon_repository/?repository_url=https%3A%2F%2Fgithub.com%2FFABBricate-IT-Solutions%2Fklar-ha-nlu), install **Klar NLU** (not **Klar NLU (Staging)**), and start it. Staging is a second App for release candidates. A reboot starts the App; it does not install another copy. Details: [App docs](../../addon/DOCS.md).
3. On the App page, turn **Show in sidebar** on. That sidebar entry is the App and it stays listed under Settings → Apps.
4. [Add the integration](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu) and pick **Use the Klar NLU App or Docker**. URL: `http://klar-nlu:10520`. If the App is already in the sidebar, the form suggests this. Do not also start the bundled engine.
5. Add the integration and pick **Use the Klar NLU App or Docker**. On a fresh App install Klar mints a write token and the integration claims it — no manual paste for the first Assist command. Paste a token only for LAN clients outside Home Assistant.

**Klar engine** in the sidebar is the bundled engine inside Home Assistant. It is not an App, so it does not appear under Settings → Apps. If you can open Klar from the sidebar after removing the App, that is this panel. Reinstall **Klar NLU** under Apps and point the integration at the App.

### Without Supervisor — integration only

Same Marketplace steps, then [add the integration](https://my.home-assistant.io/redirect/config_flow_start/?domain=klar_nlu) and keep **Start the bundled engine (no App)**. Assist works. Settings and Lab are not in the sidebar (the engine binds loopback inside Core).

Docker instead of bundled: run the image, then pick **Use the Klar NLU App or Docker** with `http://127.0.0.1:10520`. See [Home Assistant](home-assistant.md).

## 2. Expose entities to Assist

Klar only steers what Assist may see (default). Settings → Voice assistants → **Expose**.

Turn on the lights, covers, climate, locks, fans, media players, timers, lists, and scenes you want to talk to. Leave hidden sensors and infrastructure off.

If Assist says the device is missing, it is usually not exposed — not a language problem. Details: [troubleshooting](troubleshooting.md).

## 3. Assist pipeline

Settings → Voice assistants → edit the pipeline:

- **Conversation agent:** `Klar` (`conversation.klar_nlu`)
- **Speech-to-text (STT):** `klar-voice` (`stt.klar_voice` via Wyoming port `10541` — built-in local ONNX Whisper/Parakeet/Cohere, live-streaming GPU, or forwarding to any HA STT entity) or any STT engine you prefer.
- **Text-to-speech (TTS):** `Klar Voice TTS` (`tts.klar_nlu_klar_voice_tts` — built-in Kokoro/Piper ONNX, PicoTTS, NeuTTS-Mini, MingTTS, QwenTTS, Supertonic & PocketTTS with zero-FFmpeg streaming) or any TTS engine you prefer.

**Expose** lists assistants, not conversation agents. Klar does not add a column. You will see Assist, and Alexa if that integration is installed. Expose lights and other devices to **Assist**. Alexa is a different assistant. Then edit the Assist pipeline and set the conversation agent to Klar.

## Voice satellite

A Voice PE, Satellite1, or 3rd Reality Assist satellite is the microphone and speaker.

- Wake word: runs directly on the satellite (e.g. **Okay Nabu**, **Hey Jarvis**, **Hey Mycroft**). Say the wake word, then the command. Klar automatically strips satellite wakeword chimes.
- The pipeline that satellite uses runs conversation agent **Klar**, optionally paired with **Klar Voice** (`stt.klar_voice`) for speaker recognition, VoxLock, person LED colors & Turbo Preset and **Klar Voice TTS** (`tts.klar_nlu_klar_voice_tts`) for streaming speech output.

Do not set an LLM as the conversation engine. Assist would skip Klar and the model could control devices.

Local Faster Whisper: Klar exports a bias list (`klar_nlu.export_asr_boost` → `config/klar_nlu_asr_boost.txt`) for `--initial-prompt`. Details and Distil warning: [Home Assistant — ASR boost](home-assistant.md#asr-boost-whisper). RC testing uses release channel **Staging** ([Releases](releases.md#staging-release-candidates)).

The integration registers the **Klar home** Lovelace card (`klar-home-card`) and adds a **Klar** sidebar view on first setup so the last Assist turn is visible without hunting the card picker. That is not the operator console. The bundled engine’s operator UI is the sidebar item **Klar engine**.

The Klar device lists eight entities. The starred one is the conversation agent **Klar NLU**. If it says Disabled, enable it — Assist will not offer a disabled agent. The four last-turn sensors are diagnostic. **Personality** is the voice. The bell under Configuration is **Short confirmation**. Leave it off. On, a single successful light or switch on/off plays a short chime instead of a spoken reply.

## 4. Five phrases

Use Assist after the pipeline is saved. On Home Assistant OS, the App sidebar **Klar NLU** also has **Lab**.

| Say | Expect |
|-----|--------|
| Turn on the living room light | Living-room lights on |
| Set the garage door to 40% | Cover position 40% |
| Turn the lights off and set heat to 21 | Two steps: lights off, climate 21 |
| Pause the living room TV | Media pause on that player |
| Play Queen | Music Assistant search-and-play on a music player |
| What’s the temperature outside? | Outdoor `weather.*` reading (not a thermostat) |
| What’s on my calendar tomorrow? | Calendar list for tomorrow |
| What’s new? | Short overview ([News](home-assistant.md#news)) |

German works in the same pipeline: `Licht im Wohnzimmer an`, `Spiel Queen`.

Need a player in a room? Name the area (`Play the playlist Chill in the living room`). Klar does not invent playlists or artists that Music Assistant cannot resolve. If play says Done but nothing starts, Music Assistant did not land a matching track — try a clearer title, or check the player is a MASS player in that room.

Temperatures spoken in °F: App → **Settings → unit system → imperial** (HA climate/weather values are converted).

## 5. House mapping

On Home Assistant OS open sidebar **Klar NLU** (the App, not Lovelace **Klar**). **House → Mapping**. Voice, languages, and the LLM live under **Settings**.

If Assist asks “which lamp?” or misses a nickname, add an alias or accept a room suggestion there. That overlay sits on top of Home Assistant names — HA stays the device database.

Without the App, Mapping is the engine UI on `http://127.0.0.1:10520` inside Core, which a phone cannot reach. Aliases can still be set as entity aliases in Home Assistant.

## Next

- [Troubleshooting and privacy](troubleshooting.md) — expose filter, token, support bundle
- [Home Assistant](home-assistant.md) — personalities, LLM refine, App, Docker, registry sync
- [API](api.md) — `POST /api/v2/parse` and the operator UI
