# syntax=docker/dockerfile:1
# The toolchain alone, which bench/fullstack/build.mjs builds the app with.
FROM rust:1.101.0-trixie@sha256:5acc77a1b13f4770295cabb9bec92ad15fea1f773af2e468a26af954b2fb31be AS tools
RUN rustup target add wasm32-unknown-unknown
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    CARGO_HOME=/var/cache/cargo cargo install cargo-leptos --version =0.3.14 --locked --root /usr/local/cargo

FROM tools AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
# Builds of this app share its target cache: one at a time (`locked`), and with the
# sources touched first, since cargo goes by file times and a checkout older than the last build
# would get that build's crates.
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    --mount=type=cache,id=bench-fullstack-leptos.target,target=/src/target,sharing=locked \
    find . -name target -prune -o -type f -exec touch {} + \
    && cargo leptos build --release --cargo-locked && mkdir -p /out && cp target/release/item-page-leptos /out/server && cp -r target/site /out/site

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
COPY --from=build /out/server /app/server
COPY --from=build /out/site /app/site
ENV LEPTOS_OUTPUT_NAME=item_page \
    LEPTOS_SITE_ROOT=site \
    LEPTOS_SITE_PKG_DIR=pkg \
    LEPTOS_SITE_ADDR=0.0.0.0:8080 \
    LEPTOS_RELOAD_PORT=3001 \
    LEPTOS_ENV=PROD
EXPOSE 8080
CMD ["/app/server"]
