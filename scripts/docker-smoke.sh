#!/usr/bin/env bash
# Start a Klar image the way the Supervisor does, wait for /api/v2/health, stop with SIGTERM,
# require a clean exit.
set -euo pipefail

image="${1:?usage: docker-smoke.sh <image> [name]}"
name="${2:-klar-smoke-$$}"
port_http="${KLAR_SMOKE_HTTP_PORT:-10520}"

cleanup() {
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker volume rm -f "${name}-data" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# The Supervisor owns /data as root and writes options.json with mode 0600. An image that
# cannot write there never starts as an add-on (#595).
docker volume create "${name}-data" >/dev/null
docker run --rm -v "${name}-data:/data" alpine:3.25 sh -c \
  'echo "{}" > /data/options.json && chown -R 0:0 /data && chmod 755 /data && chmod 600 /data/options.json'

docker run -d --name "$name" \
  -p "127.0.0.1:${port_http}:10520" \
  -v "${name}-data:/data" \
  "$image"

ok=0
for _ in $(seq 1 60); do
  if health="$(curl -sf "http://127.0.0.1:${port_http}/api/v2/health")" \
    && grep -q '"ok":true' <<<"$health" \
    && grep -q '"wyoming_stt_up":true' <<<"$health"; then
    ok=1
    break
  fi
  sleep 1
done
if [[ "$ok" != "1" ]]; then
  docker logs "$name" >&2 || true
  echo "container never became healthy" >&2
  exit 1
fi

# docker stop sends SIGTERM, then SIGKILL after the grace period.
docker stop -t 15 "$name" >/dev/null
status="$(docker inspect -f '{{.State.Status}}' "$name")"
code="$(docker inspect -f '{{.State.ExitCode}}' "$name")"
if [[ "$status" != "exited" ]]; then
  echo "expected exited after SIGTERM, got ${status}" >&2
  exit 1
fi
case "$code" in
  0 | 143) ;;
  *)
    echo "unexpected exit code after SIGTERM: ${code}" >&2
    exit 1
    ;;
esac
echo "smoke ok: SIGTERM stop exit=${code}"
