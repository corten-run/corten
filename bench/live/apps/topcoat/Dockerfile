# syntax=docker/dockerfile:1@sha256:4edf897a3ffa55b89f906fc8cc78afdb3f1834cc9c7083565e611a8a7d5fe99e
FROM rust:1.101.0-trixie@sha256:5acc77a1b13f4770295cabb9bec92ad15fea1f773af2e468a26af954b2fb31be AS tools
ENV CARGO_BUILD_JOBS=2
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    CARGO_HOME=/var/cache/cargo cargo install topcoat-cli --version 0.12.1 --locked --root /usr/local/cargo

FROM tools AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    --mount=type=cache,id=live-parity-topcoat,target=/src/target,sharing=locked \
    find src static -type f -exec touch {} + \
    && cargo build --release --locked && topcoat asset bundle --release \
    && mkdir -p /out && cp target/release/live-parity-topcoat /out/server && cp -r target/release/assets /out/assets

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
COPY --from=build /out/ /app/
ENV HOST=0.0.0.0 PORT=8080
USER 65534:65534
EXPOSE 8080
CMD ["/app/server"]
