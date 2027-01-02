"""POST to the Klar engine, trying Supervisor host aliases when needed."""

from __future__ import annotations

import time
from typing import Any

import aiohttp

from .const import engine_url_candidates
from .contracts import validate_v2_payload

# Total wall-clock budget across all URL candidates so a stuck engine never hangs
# the Assist pipeline past the satellite's timeout (issue #683).
_PARSE_BUDGET_S = 8.0
_PARSE_PER_HOST_S = 5.0


class SchemaError(ValueError):
    """The engine answered, but the V2 body failed the contract (H-13)."""


async def post_parse(
    session: aiohttp.ClientSession,
    url: str,
    body: dict[str, Any],
    headers: dict[str, str],
) -> tuple[dict[str, Any] | None, Exception | None]:
    last_err: Exception | None = None
    deadline = time.monotonic() + _PARSE_BUDGET_S
    for base in engine_url_candidates(url):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            last_err = TimeoutError("Klar parse timed out")
            break
        try:
            async with session.post(
                f"{base}/api/v2/parse",
                json=body,
                headers=headers,
                timeout=aiohttp.ClientTimeout(total=min(_PARSE_PER_HOST_S, remaining)),
            ) as resp:
                resp.raise_for_status()
                speaker_id = (resp.headers.get("X-Klar-Speaker-Id") or "").strip()
                raw = await resp.json()
            try:
                validated = validate_v2_payload(raw)
                if speaker_id:
                    validated["_speaker_id"] = speaker_id
                return validated, None
            except ValueError as err:
                # Schema failures are not "unreachable" — the engine did answer.
                return None, SchemaError(str(err))
        except Exception as err:  # noqa: BLE001 — boundary to the local engine
            # TimeoutError stringifies to "" in Python — keep a readable hint.
            last_err = TimeoutError("Klar parse timed out") if isinstance(err, TimeoutError) else err
    return None, last_err
