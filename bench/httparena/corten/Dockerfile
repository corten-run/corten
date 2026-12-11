FROM rust:1-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libzstd-dev && rm -rf /var/lib/apt/lists/*
ENV ZSTD_SYS_USE_PKG_CONFIG=1
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY bench/httparena/corten ./bench/httparena/corten
WORKDIR /src/bench/httparena/corten
ENV CARGO_HOME=/var/cache/cargo
RUN --mount=type=cache,target=/var/cache/cargo \
    cargo build --release --locked && cp target/release/httparena-corten /server

# Use the same allocator settings as the Dockerfile `corten new` writes.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends libzstd1 libjemalloc2 && rm -rf /var/lib/apt/lists/*
ENV LD_PRELOAD=libjemalloc.so.2
ENV MALLOC_CONF=background_thread:true,tcache_max:524288
COPY --from=build /server /server
ENV HOST=0.0.0.0
CMD ["/server"]
