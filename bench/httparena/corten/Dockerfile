FROM rust:1-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libzstd-dev python3 python3-brotli openssl && rm -rf /var/lib/apt/lists/*
ENV ZSTD_SYS_USE_PKG_CONFIG=1
WORKDIR /src
ENV CARGO_HOME=/var/cache/cargo
RUN rustup component add llvm-tools
# Install the CLI from the same Corten revision as the app, outside the Cargo cache.
RUN --mount=type=cache,target=/var/cache/cargo \
    cargo install --locked --root /usr/local --git https://github.com/corten-run/corten \
        --rev 2f4ea4e1beda568d2b79901bb5163261324f9fd5 corten-cli
COPY Cargo.toml Cargo.lock ./
RUN --mount=type=cache,target=/var/cache/cargo cargo fetch --locked
COPY src ./src
COPY train.py ./
RUN --network=none --mount=type=cache,target=/var/cache/cargo \
    mkdir /certs /data && \
    openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost \
        -addext subjectAltName=DNS:localhost -keyout /certs/server.key -out /certs/server.crt && \
    python3 train.py --fixture && \
    CARGO_NET_OFFLINE=true corten build --locked --profile-from python3 train.py && \
    cp target/release/httparena-corten /server

# Use the same allocator settings as the Dockerfile `corten new` writes.
FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends libzstd1 libjemalloc2 && rm -rf /var/lib/apt/lists/*
ENV LD_PRELOAD=libjemalloc.so.2
ENV MALLOC_CONF=background_thread:true,tcache_max:524288
COPY --from=build /server /server
ENV HOST=0.0.0.0
CMD ["/server"]
