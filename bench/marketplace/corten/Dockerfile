# The root context supplies the same local framework as the other Corten benchmarks.
FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libzstd-dev && rm -rf /var/lib/apt/lists/*
ENV ZSTD_SYS_USE_PKG_CONFIG=1
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
RUN --mount=type=cache,target=/var/cache/cargo \
    --mount=type=cache,id=bench-marketplace-corten.target,target=/src/bench/marketplace/corten/target,sharing=locked \
    find crates bench/marketplace/corten -name target -prune -o -type f -exec touch {} + \
    && cargo build --manifest-path bench/marketplace/corten/Cargo.toml --release --locked \
    && cp bench/marketplace/corten/target/release/marketplace-corten /server

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
RUN apt-get update && apt-get install -y --no-install-recommends libzstd1 ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /server /server
ENV PORT=8080 HOST=0.0.0.0
EXPOSE 8080
CMD ["/server"]
