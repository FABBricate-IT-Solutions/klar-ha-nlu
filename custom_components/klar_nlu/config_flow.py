from __future__ import annotations

from typing import Any
from urllib.parse import urlparse

import voluptuous as vol
from aiohttp import ClientError, ClientTimeout
from homeassistant import config_entries
from homeassistant.core import callback
from homeassistant.data_entry_flow import FlowResult
from homeassistant.helpers import selector
from homeassistant.helpers.aiohttp_client import async_get_clientsession

from .addon_host import async_refresh_klar_hosts
from .const import (
    CHANNEL_STABLE,
    CHANNEL_STAGING,
    CONF_ALLOW_LLM_TOOLS,
    CONF_ASSIST_FILTER,
    CONF_CALENDAR_LLM,
    CONF_CHANNEL,
    CONF_FALLBACK_AGENT,
    CONF_LANGUAGES,
    CONF_MODE,
    CONF_NLU_RAG,
    CONF_PERSONALITY,
    CONF_QUIET_ACK,
    CONF_REFINE_PROMPT,
    CONF_REFINE_SPEECH,
    CONF_TOKEN,
    CONF_URL,
    DEFAULT_ADDON_URL,
    DEFAULT_ASSIST_FILTER,
    DEFAULT_CHANNEL,
    DEFAULT_STAGING_ADDON_URL,
    DEFAULT_URL,
    DOMAIN,
    MODE_LOCAL,
    MODE_REMOTE,
    apply_discovered_host,
    channel_for_addon_slug,
    engine_headers,
    engine_url_candidates,
    is_managed_engine_url,
    resolve_channel,
    resolve_engine_target,
)
from .setup_token import async_claim_setup_token

# Leftover product knobs from older options forms. Assist falls back to these
# only when the engine settings cache is empty. The operator UI owns them now.
_PRODUCT_OPTION_KEYS = (
    CONF_PERSONALITY,
    CONF_LANGUAGES,
    CONF_REFINE_SPEECH,
    CONF_REFINE_PROMPT,
    CONF_NLU_RAG,
    CONF_QUIET_ACK,
    CONF_CALENDAR_LLM,
    CONF_ALLOW_LLM_TOOLS,
)


def _on_supervisor(hass: Any) -> bool:
    components = getattr(getattr(hass, "config", None), "components", None) or []
    return "hassio" in components


_ADDON_SIDEBAR = {
    "klar_nlu": "Klar",
    "klar_nlu_staging": "Klar (Staging)",
}


def _panel_component(panel: object) -> str:
    name = getattr(panel, "component_name", None)
    if name:
        return str(name)
    if isinstance(panel, dict):
        return str(panel.get("component_name") or "")
    return ""


def detected_klar_apps(hass: Any) -> list[str]:
    panels = (getattr(hass, "data", None) or {}).get("frontend_panels") or {}
    if not isinstance(panels, dict):
        return []
    found: list[str] = []
    for path, title in _ADDON_SIDEBAR.items():
        panel = panels.get(path)
        if panel is not None and _panel_component(panel) == "hassio":
            found.append(title)
    return found


def addon_status_note(hass: Any) -> str:
    names = detected_klar_apps(hass)
    lang = str(getattr(getattr(hass, "config", None), "language", "") or "")
    german = lang.startswith("de")
    if not names:
        return (
            "Keine Klar-App in der Sidebar erkannt."
            if german
            else "No Klar App is currently in the sidebar."
        )
    listed = ", ".join(names)
    if german:
        return f"Erkannt: {listed}. Engine auf App oder mitgelieferte Engine stellen."
    return f"Detected: {listed}. Set Engine to the App or the bundled process."


def _options_schema() -> vol.Schema:
    # Connection glue only. Product knobs stay off this form.
    return vol.Schema(
        {
            vol.Optional(CONF_MODE, default=MODE_LOCAL): selector.SelectSelector(
                selector.SelectSelectorConfig(
                    options=[MODE_LOCAL, MODE_REMOTE],
                    translation_key="engine_mode",
                    mode=selector.SelectSelectorMode.LIST,
                )
            ),
            vol.Optional(CONF_URL): str,
            vol.Optional(CONF_TOKEN): str,
            vol.Optional(CONF_ASSIST_FILTER, default=DEFAULT_ASSIST_FILTER): (
                selector.BooleanSelector()
            ),
            vol.Optional(CONF_CHANNEL, default=DEFAULT_CHANNEL): selector.SelectSelector(
                selector.SelectSelectorConfig(
                    options=[CHANNEL_STABLE, CHANNEL_STAGING],
                    translation_key="release_channel",
                    mode=selector.SelectSelectorMode.LIST,
                )
            ),
        }
    )


USER_SCHEMA = vol.Schema(
    {
        vol.Required(CONF_MODE, default=MODE_LOCAL): selector.SelectSelector(
            selector.SelectSelectorConfig(
                options=[MODE_LOCAL, MODE_REMOTE],
                translation_key="engine_mode",
                mode=selector.SelectSelectorMode.LIST,
            )
        ),
        vol.Optional(CONF_CHANNEL, default=DEFAULT_CHANNEL): selector.SelectSelector(
            selector.SelectSelectorConfig(
                options=[CHANNEL_STABLE, CHANNEL_STAGING],
                translation_key="release_channel",
                mode=selector.SelectSelectorMode.LIST,
            )
        ),
        vol.Optional(CONF_URL, default=DEFAULT_URL): str,
        vol.Optional(CONF_TOKEN): str,
    }
)


def _valid_engine_url(url: str) -> bool:
    parsed = urlparse(url)
    return parsed.scheme in {"http", "https"} and bool(parsed.netloc) and not parsed.username


async def _probe_engine(hass: Any, url: str, token: str | None) -> bool:
    """H-22: refuse a config that cannot answer GET /api/settings."""
    session = async_get_clientsession(hass)
    headers = engine_headers(token)
    for base in engine_url_candidates(url):
        try:
            async with session.get(
                f"{base}/api/settings",
                headers=headers,
                timeout=ClientTimeout(total=5),
            ) as resp:
                if resp.status < 500:
                    return True
        except (ClientError, TimeoutError, OSError):
            continue
    return False


def _keep_product_options(existing: dict[str, Any]) -> dict[str, Any]:
    return {key: existing[key] for key in _PRODUCT_OPTION_KEYS if key in existing}


def suggested_setup(
    apps: list[str], hosts: dict[str, str] | None = None
) -> dict[str, str]:
    """Prefer the running App over a second bundled engine."""
    found = hosts or {}
    if "Klar" in apps or "Klar NLU" in apps:
        return {
            CONF_MODE: MODE_REMOTE,
            CONF_URL: apply_discovered_host(DEFAULT_ADDON_URL, found),
            CONF_CHANNEL: CHANNEL_STABLE,
        }
    if "Klar (Staging)" in apps or "Klar NLU (Staging)" in apps:
        return {
            CONF_MODE: MODE_REMOTE,
            CONF_URL: apply_discovered_host(DEFAULT_STAGING_ADDON_URL, found),
            CONF_CHANNEL: CHANNEL_STAGING,
        }
    return {
        CONF_MODE: MODE_LOCAL,
        CONF_URL: DEFAULT_URL,
        CONF_CHANNEL: CHANNEL_STABLE,
    }


class KlarConfigFlow(config_entries.ConfigFlow, domain=DOMAIN):
    VERSION = 1
    _reauth_entry: config_entries.ConfigEntry | None = None

    async def async_step_user(self, user_input: dict | None = None) -> FlowResult:
        if self._async_current_entries() and self._reauth_entry is None:
            return self.async_abort(reason="already_configured")
        hosts = await async_refresh_klar_hosts(self.hass)
        if user_input is not None:
            await self.async_set_unique_id(DOMAIN)
            mode, url = resolve_engine_target(
                mode=user_input.get(CONF_MODE, MODE_LOCAL),
                channel=resolve_channel(user_input.get(CONF_CHANNEL)),
                url=user_input.get(CONF_URL),
                supervisor=_on_supervisor(self.hass),
                addon_hosts=hosts,
            )
            channel = resolve_channel(user_input.get(CONF_CHANNEL))
            if not _valid_engine_url(url):
                return self._user_form(errors={"base": "invalid_url"}, suggested=user_input)
            token = (user_input.get(CONF_TOKEN) or "").strip()
            # 6.6: App installs mint a token; claim it so the first command needs no paste.
            if mode == MODE_REMOTE and not token:
                claimed = await async_claim_setup_token(self.hass, url)
                if claimed:
                    token = claimed
            if mode == MODE_REMOTE and not await _probe_engine(self.hass, url, token or None):
                return self._user_form(errors={"base": "cannot_connect"}, suggested=user_input)
            data = {
                CONF_MODE: mode,
                CONF_URL: url,
                CONF_CHANNEL: channel,
            }
            if token:
                data[CONF_TOKEN] = token
            if self._reauth_entry is not None:
                self.hass.config_entries.async_update_entry(self._reauth_entry, data=data)
                await self.hass.config_entries.async_reload(self._reauth_entry.entry_id)
                return self.async_abort(reason="reauth_successful")
            return self.async_create_entry(
                title="Klar",
                data=data,
            )
        return self._user_form(hosts=hosts)

    async def async_step_reauth(self, entry_data: dict[str, Any]) -> FlowResult:
        del entry_data
        self._reauth_entry = self.hass.config_entries.async_get_entry(self.context["entry_id"])
        return await self.async_step_user()

    def _user_form(
        self,
        *,
        errors: dict[str, str] | None = None,
        suggested: dict[str, Any] | None = None,
        hosts: dict[str, str] | None = None,
    ) -> FlowResult:
        apps = detected_klar_apps(self.hass)
        return self.async_show_form(
            step_id="user",
            data_schema=self.add_suggested_values_to_schema(
                USER_SCHEMA,
                suggested if suggested is not None else suggested_setup(apps, hosts),
            ),
            errors=errors,
            description_placeholders={"apps": addon_status_note(self.hass)},
        )

    async def async_step_hassio(self, discovery_info) -> FlowResult:
        slug = getattr(discovery_info, "slug", None) or "klar-nlu"
        host = str(slug).replace("_", "-")
        return await self.async_step_user(
            {
                CONF_MODE: MODE_REMOTE,
                CONF_URL: f"http://{host}.local.hass.io:10520",
                CONF_CHANNEL: channel_for_addon_slug(slug),
            }
        )

    @staticmethod
    @callback
    def async_get_options_flow(
        config_entry: config_entries.ConfigEntry,
    ) -> config_entries.OptionsFlow:
        return KlarOptionsFlow()


class KlarOptionsFlow(config_entries.OptionsFlow):
    async def async_step_init(
        self, user_input: dict[str, Any] | None = None
    ) -> FlowResult:
        hosts = await async_refresh_klar_hosts(self.hass)
        if user_input is not None:
            data = _keep_product_options(dict(self.config_entry.options))
            data.pop(CONF_FALLBACK_AGENT, None)
            channel = resolve_channel(user_input.get(CONF_CHANNEL))
            mode, url = resolve_engine_target(
                mode=user_input.get(
                    CONF_MODE,
                    self.config_entry.options.get(
                        CONF_MODE, self.config_entry.data.get(CONF_MODE, MODE_LOCAL)
                    ),
                ),
                channel=channel,
                url=(user_input.get(CONF_URL) or "").strip()
                or self.config_entry.options.get(CONF_URL)
                or self.config_entry.data.get(CONF_URL)
                or "",
                supervisor=_on_supervisor(self.hass),
                addon_hosts=hosts,
            )
            data[CONF_MODE] = mode
            data[CONF_CHANNEL] = channel
            if url:
                if not _valid_engine_url(url):
                    return self.async_show_form(
                        step_id="init",
                        data_schema=self.add_suggested_values_to_schema(
                            _options_schema(), user_input
                        ),
                        errors={"base": "invalid_url"},
                        description_placeholders={"apps": addon_status_note(self.hass)},
                    )
                data[CONF_URL] = url
            self.hass.config_entries.async_update_entry(
                self.config_entry,
                data={
                    **dict(self.config_entry.data),
                    CONF_MODE: mode,
                    CONF_URL: url,
                    CONF_CHANNEL: channel,
                },
            )
            token = (user_input.get(CONF_TOKEN) or "").strip()
            if token:
                data[CONF_TOKEN] = token
            if CONF_ASSIST_FILTER in user_input:
                data[CONF_ASSIST_FILTER] = bool(user_input[CONF_ASSIST_FILTER])
            else:
                data[CONF_ASSIST_FILTER] = bool(
                    self.config_entry.options.get(
                        CONF_ASSIST_FILTER, DEFAULT_ASSIST_FILTER
                    )
                )
            return self.async_create_entry(data=data)
        suggested = {
            CONF_ASSIST_FILTER: DEFAULT_ASSIST_FILTER,
            CONF_MODE: self.config_entry.options.get(
                CONF_MODE, self.config_entry.data.get(CONF_MODE, MODE_LOCAL)
            ),
            CONF_CHANNEL: resolve_channel(
                self.config_entry.options.get(
                    CONF_CHANNEL, self.config_entry.data.get(CONF_CHANNEL)
                )
            ),
            **self.config_entry.options,
        }
        if CONF_URL not in suggested:
            suggested[CONF_URL] = self.config_entry.data.get(CONF_URL, "")
        suggested[CONF_CHANNEL] = resolve_channel(
            suggested.get(CONF_CHANNEL, self.config_entry.data.get(CONF_CHANNEL))
        )
        suggested[CONF_MODE] = suggested.get(
            CONF_MODE, self.config_entry.data.get(CONF_MODE, MODE_LOCAL)
        )
        if is_managed_engine_url(suggested.get(CONF_URL)):
            suggested[CONF_MODE], suggested[CONF_URL] = resolve_engine_target(
                mode=suggested[CONF_MODE],
                channel=suggested[CONF_CHANNEL],
                url=suggested.get(CONF_URL),
                supervisor=_on_supervisor(self.hass),
                addon_hosts=hosts,
            )
        return self.async_show_form(
            step_id="init",
            data_schema=self.add_suggested_values_to_schema(_options_schema(), suggested),
            description_placeholders={"apps": addon_status_note(self.hass)},
        )
