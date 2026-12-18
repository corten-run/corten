# The arena entry's Dockerfile, built against a Corten source tree copied into the context
# (corten/) instead of a git revision, so unpushed experiments build the same way as main.
FROM rust:1-trixie AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libzstd-dev python3 python3-brotli openssl && rm -rf /var/lib/apt/lists/*
ENV ZSTD_SYS_USE_PKG_CONFIG=1
WORKDIR /src
RUN rustup component add llvm-tools
COPY corten /corten
RUN cargo install --locked --root /usr/local --path /corten/crates/corten-cli
COPY Cargo.toml Cargo.lock ./
COPY src ./src
# Re-resolve only the corten packages to the copied tree; every other locked version stays.
RUN cargo fetch && cargo tree -p corten-run --depth 0
COPY train.py ./
RUN --network=none \
    mkdir /certs /data && \
    openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=127.0.0.1 \
        -addext subjectAltName=IP:127.0.0.1 -keyout /certs/server.key -out /certs/server.crt && \
    python3 train.py --fixture && \
    CARGO_NET_OFFLINE=true corten build --locked --profile-from python3 train.py && \
    cp target/release/httparena-corten /server && cp Cargo.lock /server.lock

FROM debian:trixie-slim
RUN apt-get update && apt-get install -y --no-install-recommends libzstd1 libjemalloc2 && rm -rf /var/lib/apt/lists/*
ENV LD_PRELOAD=libjemalloc.so.2
ENV MALLOC_CONF=background_thread:true,tcache_max:524288
COPY --from=build /server /server
COPY --from=build /server.lock /server.lock
ENV HOST=0.0.0.0
CMD ["/server"]