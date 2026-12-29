# syntax=docker/dockerfile:1
# The toolchain alone, which bench/fullstack/build.mjs builds the app with.
FROM rust:1.101.0-trixie@sha256:5acc77a1b13f4770295cabb9bec92ad15fea1f773af2e468a26af954b2fb31be AS tools
# The Topcoat CLI bundles the assets the binary declares (stylesheets, the runtime's script).
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    CARGO_HOME=/var/cache/cargo cargo install topcoat-cli --version =0.12.1 --locked --root /usr/local/cargo

FROM tools AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
# Builds of this app share its target cache: one at a time (`locked`), and with the
# sources touched first, since cargo goes by file times and a checkout older than the last build
# would get that build's crates.
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    --mount=type=cache,id=bench-fullstack-topcoat.target,target=/src/target,sharing=locked \
    find . -name target -prune -o -type f -exec touch {} + \
    && cargo build --release --locked && topcoat asset bundle --release \
    && mkdir -p /out && cp target/release/item-page-topcoat /out/server && cp -r target/release/assets /out/assets

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
# The bundle sits next to the binary, where `AssetBundle::load` looks for it.
COPY --from=build /out/ /app/
ENV HOST=0.0.0.0 \
    PORT=8080
EXPOSE 8080
CMD ["/app/server"]
