# Mehrstufiger Build: binär bauen, schlank ausliefern.
# reqwest/SeaORM nutzen rustls bzw. reines SQL — kein OpenSSL nötig.

FROM rust:1.94-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 app
COPY --from=build /src/target/release/forbidden-lands-server /usr/local/bin/
USER app
ENV BIND_ADDR=0.0.0.0:8787
ENTRYPOINT ["forbidden-lands-server"]
CMD ["serve"]
