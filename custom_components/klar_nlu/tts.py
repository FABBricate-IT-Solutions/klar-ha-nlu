"""Native Home Assistant TTS entity powered by Klar Voice's pure-Rust TTS engine."""

from __future__ import annotations

import logging
from typing import Any

from aiohttp import ClientTimeout
from homeassistant.components.tts import TextToSpeechEntity, TtsAudioType
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.helpers.device_registry import DeviceInfo
from homeassistant.helpers.entity_platform import AddEntitiesCallback

from .const import CONF_TOKEN, CONF_URL, DEFAULT_URL, DOMAIN, engine_headers, engine_url_candidates

_LOGGER = logging.getLogger(__name__)
_TTS_TIMEOUT = ClientTimeout(total=30)

_SUPPORTED_LANGUAGES = [
    "de", "de-DE", "de-AT", "de-CH", "en", "en-US", "en-GB", "fr", "es", "it", "nl", "pl",
    "pt", "pt-BR", "da", "sv", "nb", "fi", "cs", "sk", "hu", "ro", "bg", "el", "hr", "sl",
    "sr", "uk", "tr", "ar", "he", "fa", "ur", "hi", "bn", "id", "ms", "th", "vi", "ja",
    "ko", "zh-CN", "zh-TW", "zh-HK", "ca", "eu", "gl", "af", "et", "lt", "lv", "is", "sw",
]


async def async_setup_entry(
    hass: HomeAssistant,
    entry: ConfigEntry,
    async_add_entities: AddEntitiesCallback,
) -> None:
    async_add_entities([KlarVoiceTTSEntity(hass, entry)])


class KlarVoiceTTSEntity(TextToSpeechEntity):
    _attr_has_entity_name = True
    _attr_name = "Klar Voice TTS"

    def __init__(self, hass: HomeAssistant, entry: ConfigEntry) -> None:
        self.hass = hass
        self._entry = entry
        self._attr_unique_id = f"{entry.entry_id}_voice_tts"
        self._attr_device_info = DeviceInfo(
            identifiers={(DOMAIN, entry.entry_id)},
            name="Klar NLU",
            manufacturer="FABBricate IT Solutions",
        )

    @property
    def default_language(self) -> str:
        return (self.hass.config.language or "de").split("-")[0]

    @property
    def supported_languages(self) -> list[str]:
        return _SUPPORTED_LANGUAGES

    @property
    def supported_options(self) -> list[str]:
        return ["voice", "engine", "speed"]

    async def async_get_tts_audio(
        self,
        message: str,
        language: str,
        options: dict[str, Any] | None = None,
    ) -> TtsAudioType:
        opts = options or {}
        stored = (self.hass.data.get(DOMAIN) or {}).get(self._entry.entry_id) or {}
        base = str(
            stored.get("url")
            or self._entry.options.get(CONF_URL)
            or self._entry.data.get(CONF_URL)
            or DEFAULT_URL
        ).rstrip("/")
        token = stored.get("token") or self._entry.options.get(CONF_TOKEN) or self._entry.data.get(CONF_TOKEN)
        headers = engine_headers(str(token) if token else None, extra={"Content-Type": "application/json"})
        payload: dict[str, Any] = {"text": message, "language": language, "format": "wav"}
        for key in ("voice", "engine", "speed"):
            if opts.get(key) is not None:
                payload[key] = opts[key]
        session = async_get_clientsession(self.hass)
        for host in engine_url_candidates(base):
            try:
                async with session.post(
                    f"{host}/api/v2/voice/tts/synthesize",
                    json=payload,
                    headers=headers,
                    timeout=_TTS_TIMEOUT,
                ) as resp:
                    if resp.status == 200:
                        return ("wav", await resp.read())
                    _LOGGER.warning("Klar Voice TTS HTTP %s from %s", resp.status, host)
            except Exception as err:  # noqa: BLE001 — engine HTTP is a system boundary
                _LOGGER.debug("Klar Voice TTS error on %s: %s", host, err)
        return (None, None)
