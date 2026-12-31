FROM rust:1-slim AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY Cargo.toml .
COPY src/ src/
RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
RUN groupadd -r romanecho && useradd -r -g romanecho romanecho

COPY --from=builder /app/target/release/romanecho-monitoring /usr/local/bin/
USER romanecho
CMD ["romanecho-monitoring"]
