# syntax=docker/dockerfile:1
# Build from the repository root: docker build -f bench/nodelay/app/Dockerfile -t corten-nodelay .
FROM rust:1.100.1-trixie@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2 AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
# Sources touched first, since cargo goes by file times and a checkout older than the cache's last
# build would get that build's crates; one build at a time on the cache (`locked`).
RUN --mount=type=cache,target=/var/cache/cargo \
    --mount=type=cache,id=bench-nodelay-corten.target,target=/src/bench/nodelay/app/target,sharing=locked \
    find . -name target -prune -o -type f -exec touch {} + \
    && cd bench/nodelay/app && test -f Cargo.toml && cargo build --release && mkdir -p /out && cp target/release/nodelay-corten /out/server

FROM debian:trixie-20261123-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
COPY --from=build /out/server /app/server
ENV HOST=0.0.0.0 PORT=8080
EXPOSE 8080
CMD ["/app/server"]
