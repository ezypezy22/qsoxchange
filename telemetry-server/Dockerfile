FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

FROM debian:stable-slim
COPY --from=build /src/target/release/qsoxchange-telemetry /usr/local/bin/qsoxchange-telemetry
# The check-ins are kept in /data (a volume): a row a day per copy, no addresses.
RUN mkdir /data && chown nobody /data
ENV QSOX_TELEMETRY_ADDR=0.0.0.0:8082 QSOX_TELEMETRY_DB=/data/telemetry.db
EXPOSE 8082
USER nobody
CMD ["qsoxchange-telemetry"]
