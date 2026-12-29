# syntax=docker/dockerfile:1
FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS build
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
