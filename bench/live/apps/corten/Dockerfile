# syntax=docker/dockerfile:1
# Build from the repository root: docker build -f bench/live/apps/corten/Dockerfile -t cb-live-corten .
FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
# Builds of this app share its target cache: one at a time (`locked`), and with the
# sources touched first, since cargo goes by file times and a checkout older than the last build
# would get that build's crates.
RUN --mount=type=cache,target=/var/cache/cargo \
    --mount=type=cache,id=bench-live-corten.target,target=/src/bench/live/apps/corten/target,sharing=locked \
    find . -name target -prune -o -type f -exec touch {} + \
    && cd bench/live/apps/corten && test -f Cargo.toml && cargo build --release && mkdir -p /out && cp target/release/live-corten /out/server

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
COPY --from=build /out/server /app/server
ENV HOST=0.0.0.0 PORT=8080
EXPOSE 8080
CMD ["/app/server"]
