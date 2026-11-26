FROM rust:1.75-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release --bin mercant-backend

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=builder /app/target/release/mercant-backend /usr/local/bin/mercant-backend
EXPOSE 8080
CMD ["mercant-backend"]
