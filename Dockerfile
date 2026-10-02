# syntax=docker/dockerfile:1

FROM rust:slim-bookworm AS builder

LABEL remote="silenloc/divine"

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential cmake clang mold \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTFLAGS="-C link-arg=-fuse-ld=mold" \
    CARGO_INCREMENTAL=0 \
    CARGO_NET_RETRY=10 \
    CARGO_TERM_COLOR=always

COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/app/target,sharing=locked \
    cargo build --release \
    && cp target/release/divine /usr/local/bin/divine

FROM debian:bookworm-slim AS runtime

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system divine \
    && useradd --system --gid divine --home-dir /app --no-create-home divine

COPY --from=builder --chown=divine:divine /usr/local/bin/divine /app/divine

USER divine

ENV PORT=80

EXPOSE 80

ENTRYPOINT ["/app/divine"]
