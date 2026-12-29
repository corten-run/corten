# syntax=docker/dockerfile:1
FROM rust:1.101.0-trixie@sha256:5acc77a1b13f4770295cabb9bec92ad15fea1f773af2e468a26af954b2fb31be AS tools
RUN rustup target add wasm32-unknown-unknown
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    CARGO_HOME=/var/cache/cargo cargo install cargo-leptos --version =0.3.14 --locked --root /usr/local/cargo

FROM tools AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
ENV CARGO_BUILD_JOBS=2
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    --mount=type=cache,id=live-parity-leptos,target=/src/target,sharing=locked \
    find src public -type f -exec touch {} + \
    && cargo leptos build --release --cargo-locked \
    && mkdir -p /out && cp target/release/live-parity-leptos /out/server && cp -r target/site /out/site

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
COPY --from=build /out/ /app/
ENV LEPTOS_OUTPUT_NAME=live_parity LEPTOS_SITE_ROOT=site LEPTOS_SITE_PKG_DIR=pkg LEPTOS_SITE_ADDR=0.0.0.0:8080 LEPTOS_ENV=PROD
USER 65534:65534
EXPOSE 8080
CMD ["/app/server"]
