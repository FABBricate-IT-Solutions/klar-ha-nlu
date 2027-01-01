# Pre-built Linux gnu binary (with statically linked ONNX Runtime for Klar Voice) + UI.
# Runtime base matches the ubuntu-26.04 CI builder's glibc & libstdc++6 ABI.
# Build context is the `docker/` directory after CI copies klar, UI, notices.
FROM ubuntu:26.04

RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get upgrade -y \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        ca-certificates espeak-ng libstdc++6 \
    && rm -f /usr/bin/pebble \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /data /config

COPY klar /usr/local/bin/klar
COPY LICENSE /usr/share/doc/klar/LICENSE
COPY THIRD_PARTY /usr/share/doc/klar/THIRD_PARTY
COPY ui /usr/share/klar/ui

# Hand freed memory back at once: a burst of sentences must not keep a small host's RAM.
ENV MIMALLOC_PURGE_DELAY=0 MIMALLOC_ARENA_EAGER_COMMIT=0

# No USER: the Supervisor creates /data (and options.json, mode 0600) as root, and /config holds
# files only root can read. A non-root image cannot start as an add-on (#595).

EXPOSE 10500 10520 10541 10542

LABEL org.opencontainers.image.title="Klar" \
      org.opencontainers.image.description="Local-first 67-language deterministic NLU & Klar Voice (Wyoming STT/TTS, Speaker Recognition, VoxLock, 8-Engine Rust TTS) for Home Assistant" \
      org.opencontainers.image.source="https://github.com/FABBricate-IT-Solutions/klar-ha-nlu" \
      org.opencontainers.image.licenses="MIT" \
      org.opencontainers.image.vendor="FABBricate IT Solutions"

# Probe through the binary (V-13).
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
  CMD ["/usr/local/bin/klar", "healthcheck", "--http", "127.0.0.1:10520"]

ENTRYPOINT ["/usr/local/bin/klar"]
CMD ["--http", "0.0.0.0:10520", "--wyoming", "0.0.0.0:10500", "--wyoming-stt", "0.0.0.0:10541", "--wyoming-tts", "0.0.0.0:10542", "--config-dir", "/config", "--data-dir", "/data"]
