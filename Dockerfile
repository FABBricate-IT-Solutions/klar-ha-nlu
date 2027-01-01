# Source build → Linux gnu binary with statically linked ONNX Runtime (Klar Voice) → debian:trixie-slim.
FROM node:24-bookworm-slim AS ui
WORKDIR /ui
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web ./
# KlarBrand imports ../../../docs/klar-mark.png from web/src/components → /docs/...
COPY docs/klar-mark.png /docs/klar-mark.png
RUN npm run build

FROM rust:1.100-trixie AS build
ARG CARGO_PROFILE_RELEASE_LTO=true
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
ENV CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO} \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=${CARGO_PROFILE_RELEASE_CODEGEN_UNITS} \
    CARGO_INCREMENTAL=0
WORKDIR /src
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        python3 \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
# Pre-compile third-party crates into a cacheable Docker layer so source-only changes reuse them.
RUN mkdir -p src/bin \
    && echo 'pub fn _deps() {}' > src/lib.rs \
    && echo 'fn main() {}' > src/main.rs \
    && echo 'fn main() {}' > src/bin/export_web_contract.rs \
    && cargo build --release --locked --bin klar \
    && rm -rf src \
              target/release/.fingerprint/klar* \
              target/release/deps/*klar* \
              target/release/klar*
COPY src ./src
# assist_embed.rs include_str! → packs/assist/{code}.yaml (package 6.9)
COPY packs ./packs
COPY custom_components/klar_nlu/infra_needles.txt custom_components/klar_nlu/infra_needles.txt
COPY scripts/third-party-notices.py scripts/third-party-notices.py
COPY web/package.json web/package-lock.json ./web/
RUN touch src/lib.rs src/main.rs \
    && cargo build --release --locked --bin klar \
    && python3 scripts/third-party-notices.py > THIRD_PARTY

FROM debian:trixie-slim
RUN apt-get update \
    && DEBIAN_FRONTEND=noninteractive apt-get upgrade -y \
    && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        ca-certificates espeak-ng libstdc++6 \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /data /config

COPY --from=build /src/target/release/klar /usr/local/bin/klar
COPY --from=build /src/THIRD_PARTY /usr/share/doc/klar/THIRD_PARTY
COPY --from=ui /ui/dist /usr/share/klar/ui
COPY LICENSE /usr/share/doc/klar/LICENSE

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

# R-19 / V-13: Supervisor and Docker both probe the public health document.
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
  CMD ["/usr/local/bin/klar", "healthcheck", "--http", "127.0.0.1:10520"]

ENTRYPOINT ["/usr/local/bin/klar"]
CMD ["--http", "0.0.0.0:10520", "--wyoming", "0.0.0.0:10500", "--wyoming-stt", "0.0.0.0:10541", "--wyoming-tts", "0.0.0.0:10542", "--config-dir", "/config", "--data-dir", "/data"]
