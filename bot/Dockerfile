FROM rust:1.75-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin mercant-bot

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=builder /app/target/release/mercant-bot /usr/local/bin/mercant-bot
CMD ["mercant-bot"]
