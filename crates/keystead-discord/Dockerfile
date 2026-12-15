# syntax=docker/dockerfile:1
#
# Keystead Discord bot. Build from the repository root:
#
#   docker build -f crates/keystead-discord/Dockerfile -t keystead-discord .
#
# (crates/keystead-discord/Dockerfile.dockerignore keeps the context small.)

FROM rust:1.97-trixie AS builder
WORKDIR /src
# Only what the Cargo workspace needs to resolve. rust-toolchain.toml is left
# out on purpose: it pins Windows/Android targets the image does not need;
# the image's own 1.97 toolchain is used.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/desktop/src-tauri ./apps/desktop/src-tauri
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p keystead-discord \
    && cp target/release/keystead-discord /usr/local/bin/keystead-discord

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin keystead
COPY --from=builder /usr/local/bin/keystead-discord /usr/local/bin/keystead-discord
ENV KEYSTEAD_BOT_FILE=/data/keystead-discord.ksbot \
    RUST_LOG=info,serenity=warn
# The folder the desktop app writes the bot file into. The bot writes only
# into its subfolder keystead-discord-inbox (/neu).
VOLUME ["/data"]
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/keystead-discord"]
