# Troubleshooting and privacy

[Deutsch](../troubleshooting.md) · [English](troubleshooting.md)

Household setup first: [getting started](getting-started.md). This page covers misses, the write token, and what stays in the house.

## App twice, sidebar, setup screen again

Install **Klar NLU** once. **Klar NLU (Staging)** is a second App. A reboot starts the App (`boot: auto`); it does not install a copy.

| What you see | What it is |
|--------------|------------|
| Settings → Apps → **Klar NLU**, and a sidebar entry after **Show in sidebar** | The App. Point the integration at `http://klar-nlu:10520`. |
| Sidebar **Klar engine**, not listed under Apps | The bundled engine inside Home Assistant. Not a second App. |
| Sidebar **Klar** | Lovelace card for the last Assist turn. Not the operator UI. |
| Setup screen every time the App opens | The App could not save. Set one write token on the App, restart it, paste it into operator **Settings** and into the integration **Write token**. |

If the integration keeps asking to be set up, it is on the bundled engine and that download has not finished, or it is pointed at an App you removed. Configure → **Use the Klar NLU App or Docker**.

## Voice satellite (3rd Reality and others)

Expose does not list Klar. Expose devices to **Assist**. Edit that pipeline: conversation agent **Klar NLU**. Speech-to-text and text-to-speech show Home Assistant Cloud until a local speech App is installed. Klar does not provide them.

Wake word on the 3rd Reality Voice & Music Assistant: **Okay Nabu** (or Hey Jarvis / Hey Mycroft on the ESPHome device page). Klar has no wake word.

The bell on the Klar device (**Short confirmation**) stays off unless you want a chime instead of speech for a simple on/off. The starred entity is the conversation agent; enable it if it says Disabled.

A satellite that repeats its own answer is hearing the speaker on a shared microphone. **Keep listening on the satellite** (Settings → Voice) stays off. A finished reply then closes the microphone. A question such as “which light?” still waits for the answer. Turn the setting on only when the satellite should keep listening after chat.

## Device not found

1. **Expose.** Settings → Voice assistants → Expose. Klar’s option **Only control entities exposed to Assist** is on by default. Hidden sensors and switches are not targets.
2. **Name and area.** The entity needs a spoken name and a room in Home Assistant. Generic “light” in a room with three lamps becomes a clarify question.
3. **Mapping.** App sidebar **Klar NLU** → **House → Mapping** (not Lovelace **Klar**). Add an alias or accept a room suggestion. Do not build a second device list in Klar.
4. **Language.** The Voice assistants dropdown lists every compiled pack. Pick the pipeline language you speak (`de`, `en`, `fr`, …). Klar binds that pack for the request unless Sprachen is a single pinned locale.

The integration option **Only control entities exposed to Assist** is a developer escape hatch. Off matches hidden entities too — easier to hit the wrong device.

## Assist talks but nothing moves

- Pipeline conversation engine must be **Klar NLU**, not the chit-chat LLM.
- Engine and integration must be the same CalVer (V2: `POST /api/v2/parse` only).
- Bundled engine: wait until the GitHub Release has finished downloading into `/config/klar_nlu/`.
- App / Docker: integration URL `http://klar-nlu:10520` (HAOS) or `http://127.0.0.1:10520` (host network). If `klar-nlu` does not resolve on Supervisor, Klar also tries `http://klar-nlu.local.hass.io:10520` (or `{slug}.local.hass.io`). Do not run the App and the bundled engine together.
- Confirm / clarify never call services. Answer `yes` / `ja` on the same conversation, or name the device.

## Media and Music Assistant

- Pause / next / mute use the `media_player` you named or the one in that room.
- `Play Queen` / `Spiel Queen` needs a Music Assistant player (or a media player Klar can search on). Klar does not invent a library.
- Unavailable players are skipped. Expose the player you want.
- If Assist says Done but nothing plays, Klar rejected a weak or empty Music Assistant match. Name the playlist/track clearly and the room’s MASS player.

## Weather, climate, calendar

| You say | Klar uses |
|---------|-----------|
| What’s the weather? / Will it rain? | Exposed `weather.*` |
| What’s the temperature outside? | Same outdoor weather entity |
| How warm is it in the living room? | `climate.*` / room sensors |
| What’s on my calendar tomorrow? | `KlarGetCalendarEvents` — not weather |

Lab is parse-only (`speech` stays empty until Assist executes). If Lab shows `KlarGetCalendarEvents` but Assist speaks something else, check the pipeline conversation engine is still **Klar NLU**, and turn off calendar LLM rewrite while testing.

°F vs °C: App → Settings → **unit system** (`imperial` / `metric`). That converts spoken temps; it does not change HA’s stored unit.

## News

| Situation | What Klar does |
|-----------|----------------|
| No engine LLM | Read the headlines, then the follow-up question |
| Empty feed | Short reply, no invented stories |
| `de-AT` / `de-CH` | Regional words on top of the `de` pack |

How to use it: [Home Assistant — News](home-assistant.md#news).

## Custom phrases

Phrases saved in Rules persist under the engine data dir (`klar_nlu.json` → `custom`). A restart reloads them. If `/api/custom` is `[]` after reboot on an old build (&lt; 2026.9.5), update engine + integration together. The operator UI clears the phrase list when the engine is offline — a stale tab can look full when the store is empty.

## Languages

Compiled Assist locales (codes + names): [languages](languages.md). German and English are the hand-tuned packs; other locales are generated and smoke-tested.

## Write token

Loopback may read and write. The Supervisor network may read. Writes from Supervisor or the LAN need a token (`x-klar-token` or `Authorization: Bearer`).

| How Klar runs | Where the token lives |
|---------------|------------------------|
| Bundled engine | Created under `/config/klar_nlu/token` and sent by the integration |
| App | App option **token** → `KLAR_TOKEN`. Paste the same value into the integration **Write token** |
| Docker / cargo | `--token`, `KLAR_TOKEN`, or `--token-file` |

Empty App token means no shared secret: overlay writes from Home Assistant fail unless they come from loopback.

## Support bundle

Settings in the Klar UI (or add-on option **support_bundle**): record parse traffic under `/data/support_bundle.jsonl` (max 2000 rows). `KLAR_SUPPORT_BUNDLE=1` only seeds the first start.

Downloads are redacted:

- Conversation IDs are hashed
- Entity and area names are pseudonymized
- Raw utterance, speech, and tokens stay out unless **support_bundle_raw_text** is on (off by default)

The conversation journal (UI **Conversations**) keeps the last 200 turns for 24 hours on the box and shows the heard sentence – without it replay text, "That was wrong", and the case hand-off are dead. Raw text in **downloads**, in the result metrics, and in what the trainer LLM receives still follows **support_bundle_raw_text**.

## What never leaves the house

Parse and ranking stay on-device: no model weights inside `nlu::parse`, no phone-home. A default install makes zero outbound fetches.

Optional outbound paths stay off until you turn them on: Wikipedia/Wikidata (`web_lookup`) and news feeds (`news_briefing`) with `PATCH` or `POST /api/settings`, the engine LLM (refine / chat / assist) under Settings → LLM. Operator UI fonts are bundled (no Google Fonts). Under Home Assistant ingress the write token stays in memory, not `localStorage`. The local engine child process does not inherit the Supervisor environment.

Klar’s engine LLM may rewrite a finished confirmation or handle chat when configured (Settings → LLM). **Allow Assist tools on chat** is off by default; when on, Core Assist tool names (2026.9 prefixes) are advertised after Klar parse. NLU-RAG (off by default) may send an already-matched slice and is exclusive with those HA tools in one round.

Do not commit `KLAR_TOKEN`, `klar.token`, or unredacted bundles.
