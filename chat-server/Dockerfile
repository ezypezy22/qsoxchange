FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

FROM debian:stable-slim
COPY --from=build /src/target/release/qsoxchange-chat /usr/local/bin/qsoxchange-chat
ENV QSOX_CHAT_ADDR=0.0.0.0:8080
EXPOSE 8080
USER nobody
CMD ["qsoxchange-chat"]
