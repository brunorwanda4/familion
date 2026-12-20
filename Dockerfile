FROM rust:1-bookworm AS builder

WORKDIR /workspace
COPY . .
RUN cargo build --release -p umuryango-api-server

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /app \
    && chown 10001:10001 /app

WORKDIR /app
COPY --from=builder --chown=10001:10001 /workspace/target/release/umuryango-api-server /usr/local/bin/umuryango-api-server

USER 10001:10001
ENV HOST=0.0.0.0
EXPOSE 10000
CMD ["umuryango-api-server"]
