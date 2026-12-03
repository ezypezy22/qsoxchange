FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

FROM debian:stable-slim
COPY --from=build /src/target/release/qsoxchange-chat /usr/local/bin/qsoxchange-chat
# The callsign registrations: mount a volume here so they last when the container is replaced.
RUN mkdir /data && chown nobody:nogroup /data
VOLUME /data
ENV QSOX_CHAT_ADDR=0.0.0.0:8080 QSOX_CHAT_DATA=/data
EXPOSE 8080
USER nobody
CMD ["qsoxchange-chat"]
