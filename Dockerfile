FROM node:24-bookworm-slim AS ui
WORKDIR /web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN corepack enable pnpm && pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm run build

FROM rust:slim-bookworm AS builder
WORKDIR /code
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY resources resources
COPY --from=ui /web/dist web/dist
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/code/target \
    cargo build --locked --release && cp target/release/good-sleep /good-sleep

FROM debian:trixie-slim
RUN mkdir -p /data && chown 10001:10001 /data
COPY --from=builder /good-sleep /usr/local/bin/
USER 10001:10001
ENV GS_DATA=/data GS_BIND=0.0.0.0:8732
EXPOSE 8732
ENTRYPOINT ["/usr/local/bin/good-sleep"]
