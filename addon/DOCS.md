# Klar

Runs the **Klar** Rust engine (67-language deterministic NLU + **Klar Voice** Wyoming STT `10541`, Wyoming TTS `10542`, speaker recognition, VoxLock, built-in ONNX STT/TTS & Operator Console in sidebar **Klar**) next to Home Assistant. Assist still needs the **integration** — this App does not replace it, and installing both does not make parsing more accurate.

Household path: [getting started](../docs/en/getting-started.md) · [Einstieg](../docs/getting-started.md). Token, expose, bundle: [troubleshooting](../docs/en/troubleshooting.md).

## After start

1. Install **Klar** from Settings → Marketplace → Add from link (category Integration) if it is not already there. The badge on the repository README opens the same dialog. Before 2026.11 that was HACS → Integrations → Custom repositories.
2. Add the integration and choose **Use the Klar App or Docker**.
3. URL: `http://klar-nlu:10520`
4. Leave **token** empty on a fresh install: Klar mints one under `/data/klar.token` and the integration claims it over the Supervisor network. Set the option only when you want a fixed shared secret.
5. Personality, LLM, Klar Voice (STT/TTS/Turbo Preset), RBAC, and refine live in the Klar App / operator Settings — not in the Home Assistant options form. Assist’s conversation engine must stay **Klar**. News briefing (what to say, topic, feeds, Feedreader): [Nachrichten](../docs/home-assistant.md#nachrichten) · [News](../docs/en/home-assistant.md#news).

Do not also pick **Start the bundled engine (no App)** while this App is running.

UI: on the App page turn **Show in sidebar** on, then open **Klar**. That entry stays under Settings → Apps. **Klar engine** is the bundled engine and is not an App. Lovelace **Klar** is only the last Assist turn. Build identity and live health are under **Settings → Doctor**.

## Add-on options

| Option | Meaning |
|--------|---------|
| `token` | Shared write secret → `KLAR_TOKEN`. Empty on first start: Klar mints `/data/klar.token` and the integration claims it. |
| `support_bundle` | Record Assist requests, replies, and actions under `/data`. |
| `ui_locale` | Seeds operator chrome → `KLAR_UI_LOCALE` until App → Settings → Operator language is saved. |

Settings stay in `/data/klar_nlu.json`, recordings in `/data/support_bundle.jsonl`. In the Klar UI you can download, delete selected rows, or clear the log. Downloads are redacted (hashed conversation IDs, pseudonymized names) unless you turn on raw text in Settings. Environment `KLAR_SUPPORT_BUNDLE=1` only seeds the first start; the UI setting wins afterwards. `KLAR_UI_LOCALE` / `ui_locale` seeds the operator language until Settings is saved.

## Docker without the add-on

Pin the image tag to the engine CalVer (same as `Cargo.toml` / the GitHub Release). Current tree: **2027.1.1**.

```bash
docker run --rm --network host \
  -v /path/to/homeassistant/config:/config:ro \
  -v /path/to/klar-data:/data \
  ghcr.io/fabbricate-it-solutions/klar-nlu:2027.1.1
```

Then use `http://127.0.0.1:10520` in the integration.

## Staging / release candidate

Same add-on repository, second slug **Klar (Staging)** (`klar_nlu_staging`, image tag `staging`). URL: `http://klar-nlu-staging:10520`. Rebuild after each merge to `staging`. Bundled engine: Configure → **Release channel**. Details: [addon-staging/DOCS.md](../addon-staging/DOCS.md) and [releases](../docs/en/releases.md).
