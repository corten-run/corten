# syntax=docker/dockerfile:1
FROM rust:1.101.0-trixie@sha256:5acc77a1b13f4770295cabb9bec92ad15fea1f773af2e468a26af954b2fb31be AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
ENV CARGO_HOME=/var/cache/cargo
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo cargo build --release --locked

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
COPY static static
COPY --from=build /src/target/release/bench-proa /app/server
ENV PORT=8080
EXPOSE 8080
CMD ["/app/server"]
