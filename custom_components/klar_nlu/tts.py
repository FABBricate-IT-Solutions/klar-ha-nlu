"""Native Home Assistant streaming TTS entity powered by Klar Voice's pure-Rust TTS engine."""

from __future__ import annotations

from collections.abc import AsyncGenerator
from dataclasses import dataclass
import logging
import struct
from typing import Any

from aiohttp import ClientTimeout
from homeassistant.components.tts import TextToSpeechEntity, TtsAudioType
from homeassistant.config_entries import ConfigEntry
from homeassistant.core import HomeAssistant
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.helpers.device_registry import DeviceInfo
from homeassistant.helpers.entity_platform import AddEntitiesCallback

try:
    from homeassistant.components.tts import TTSAudioRequest, TTSAudioResponse
except ImportError:  # pragma: no cover — fallback for older HA stubs

    @dataclass
    class TTSAudioRequest:  # type: ignore[no-redef]
        language: str
        options: dict[str, Any]
        message_gen: AsyncGenerator[str]

    @dataclass
    class TTSAudioResponse:  # type: ignore[no-redef]
        extension: str
        data_gen: AsyncGenerator[bytes]


from .const import CONF_TOKEN, CONF_URL, DEFAULT_URL, DOMAIN, engine_headers, engine_url_candidates

_LOGGER = logging.getLogger(__name__)
_TTS_TIMEOUT = ClientTimeout(total=45, sock_connect=5)
_DEFAULT_STREAM_RATE = 24_000
_WAV_UNKNOWN_LEN = 0xFFFFFFFF

_SUPPORTED_LANGUAGES = [
    "de", "de-DE", "de-AT", "de-CH", "en", "en-US", "en-GB", "fr", "es", "it", "nl", "pl",
    "pt", "pt-BR", "da", "sv", "nb", "fi", "cs", "sk", "hu", "ro", "bg", "el", "hr", "sl",
    "sr", "uk", "tr", "ar", "he", "fa", "ur", "hi", "bn", "id", "ms", "th", "vi", "ja",
    "ko", "zh-CN", "zh-TW", "zh-HK", "ca", "eu", "gl", "af", "et", "lt", "lv", "is", "sw",
]


def build_streaming_wav_header(sample_rate: int, channels: int = 1) -> bytes:
    """Return a 44-byte RIFF/WAV header for live unknown-length 16-bit PCM streaming."""
    ch = 2 if channels == 2 else 1
    byte_rate = sample_rate * ch * 2
    block_align = ch * 2
    return struct.pack(
        "<4sI4s4sIHHIIHH4sI",
        b"RIFF",
        _WAV_UNKNOWN_LEN,
        b"WAVE",
        b"fmt ",
        16,
        1,
        ch,
        sample_rate,
        byte_rate,
        block_align,
        16,
        b"data",
        _WAV_UNKNOWN_LEN,
    )


def pop_ready_clauses(buf: str, *, flush: bool = False) -> tuple[list[str], str]:
    """Split streaming LLM text deltas into natural low-latency speech clauses without breaking numbers."""
    clauses: list[str] = []
    while buf:
        split_at: int | None = None
        length = len(buf)
        for idx, ch in enumerate(buf):
            next_is_digit = idx + 1 < length and buf[idx + 1].isdigit()
            strong = ch in ("!", "?", ";", "\n") or (ch in (".", ":") and not next_is_digit)
            soft_comma = ch == "," and not next_is_digit and idx >= 22
            if strong or soft_comma:
                split_at = idx + 1
                break
        if split_at is None:
            break
        piece = buf[:split_at].strip()
        buf = buf[split_at:]
        if piece:
            clauses.append(piece)
    if flush:
        tail = buf.strip()
        buf = ""
        if tail:
            clauses.append(tail)
    return clauses, buf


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
        # Declaring preferred_* lets Assist satellites receive exact 16 kHz mono 16-bit WAV
        # resampled in Rust (<0.05 ms) without spawning FFmpeg on the Home Assistant host!
        return [
            "voice",
            "engine",
            "speed",
            "preferred_format",
            "preferred_sample_rate",
            "preferred_sample_channels",
            "preferred_sample_bytes",
        ]

    def _resolve_connection(self) -> tuple[str, dict[str, str]]:
        stored = (self.hass.data.get(DOMAIN) or {}).get(self._entry.entry_id) or {}
        base = str(
            stored.get("url")
            or self._entry.options.get(CONF_URL)
            or self._entry.data.get(CONF_URL)
            or DEFAULT_URL
        ).rstrip("/")
        token = stored.get("token") or self._entry.options.get(CONF_TOKEN) or self._entry.data.get(CONF_TOKEN)
        headers = engine_headers(str(token) if token else None, extra={"Content-Type": "application/json"})
        return base, headers

    @staticmethod
    def _parse_audio_targets(opts: dict[str, Any]) -> tuple[int | None, int]:
        raw_sr = opts.get("preferred_sample_rate")
        target_sr: int | None = None
        if raw_sr is not None:
            try:
                parsed = int(raw_sr)
                if 8_000 <= parsed <= 48_000:
                    target_sr = parsed
            except (TypeError, ValueError):
                target_sr = None
        raw_ch = opts.get("preferred_sample_channels")
        target_ch = 1
        if raw_ch is not None:
            try:
                target_ch = 2 if int(raw_ch) == 2 else 1
            except (TypeError, ValueError):
                target_ch = 1
        return target_sr, target_ch

    @staticmethod
    def _build_payload(
        text: str,
        language: str,
        opts: dict[str, Any],
        *,
        audio_format: str,
        sample_rate: int | None,
        channels: int,
    ) -> dict[str, Any]:
        payload: dict[str, Any] = {
            "text": text,
            "language": language,
            "format": audio_format,
            "channels": channels,
        }
        if sample_rate is not None:
            payload["sample_rate"] = sample_rate
        for key in ("voice", "engine", "speed"):
            if opts.get(key) is not None:
                payload[key] = opts[key]
        return payload

    async def async_get_tts_audio(
        self,
        message: str,
        language: str,
        options: dict[str, Any] | None = None,
    ) -> TtsAudioType:
        opts = options or {}
        base, headers = self._resolve_connection()
        target_sr, target_ch = self._parse_audio_targets(opts)
        payload = self._build_payload(
            message,
            language,
            opts,
            audio_format="wav",
            sample_rate=target_sr,
            channels=target_ch,
        )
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

    async def async_stream_tts_audio(
        self,
        request: TTSAudioRequest,
    ) -> TTSAudioResponse:
        """Stream LLM token deltas clause-by-clause straight into Klar's zero-buffer Rust TTS stream."""
        opts = dict(request.options or {})
        base, headers = self._resolve_connection()
        target_sr, target_ch = self._parse_audio_targets(opts)
        hosts = engine_url_candidates(base)
        session = async_get_clientsession(self.hass)

        async def _stream_clause_pcm(clause: str, locked_sr: int | None) -> tuple[int, AsyncGenerator[bytes]] | None:
            payload = self._build_payload(
                clause,
                request.language,
                opts,
                audio_format="pcm",
                sample_rate=locked_sr,
                channels=target_ch,
            )
            for host in hosts:
                try:
                    resp = await session.post(
                        f"{host}/api/v2/voice/tts/stream",
                        json=payload,
                        headers=headers,
                        timeout=_TTS_TIMEOUT,
                    )
                    if resp.status == 200:
                        sr_hdr = resp.headers.get("x-sample-rate")
                        out_sr = locked_sr or (int(sr_hdr) if sr_hdr and sr_hdr.isdigit() else _DEFAULT_STREAM_RATE)

                        async def _iter_resp(r: Any = resp) -> AsyncGenerator[bytes]:
                            try:
                                async for chunk in r.content.iter_chunked(4096):
                                    if chunk:
                                        yield chunk
                            finally:
                                r.release()

                        return out_sr, _iter_resp()
                    resp.release()
                    _LOGGER.warning("Klar Voice TTS stream HTTP %s from %s", resp.status, host)
                except Exception as err:  # noqa: BLE001 — engine HTTP is a system boundary
                    _LOGGER.debug("Klar Voice TTS stream error on %s: %s", host, err)
            return None

        async def data_gen() -> AsyncGenerator[bytes]:
            buf = ""
            header_sent = False
            locked_sr = target_sr

            async def _emit_clause(clause: str) -> AsyncGenerator[bytes]:
                nonlocal header_sent, locked_sr
                opened = await _stream_clause_pcm(clause, locked_sr)
                if opened is None:
                    # Graceful fallback to buffered WAV if an older Klar engine does not expose /tts/stream.
                    ext, wav_data = await self.async_get_tts_audio(clause, request.language, opts)
                    if ext == "wav" and wav_data and len(wav_data) > 44:
                        if not header_sent:
                            locked_sr = locked_sr or struct.unpack("<I", wav_data[24:28])[0]
                            yield build_streaming_wav_header(locked_sr, target_ch)
                            header_sent = True
                        yield wav_data[44:]
                    return
                out_sr, pcm_iter = opened
                if not header_sent:
                    locked_sr = out_sr
                    yield build_streaming_wav_header(out_sr, target_ch)
                    header_sent = True
                async for pcm_chunk in pcm_iter:
                    yield pcm_chunk

            async for delta in request.message_gen:
                if not delta:
                    continue
                buf += delta
                ready, buf = pop_ready_clauses(buf, flush=False)
                for clause in ready:
                    async for out_chunk in _emit_clause(clause):
                        yield out_chunk

            tail_clauses, _ = pop_ready_clauses(buf, flush=True)
            for clause in tail_clauses:
                async for out_chunk in _emit_clause(clause):
                    yield out_chunk

        return TTSAudioResponse("wav", data_gen())
