# syntax=docker/dockerfile:1
FROM rust:1.100.1-trixie@sha256:d8efef4176c256ac3b3a94cb964ce570e37906df5a818b4e8a0993a886b5932f AS build
WORKDIR /src
COPY . .
ENV CARGO_HOME=/var/cache/cargo
# Builds of this app share its target cache: one at a time (`locked`), and with the
# sources touched first, since cargo goes by file times and a checkout older than the last build
# would get that build's crates.
RUN --mount=type=cache,id=bench-comparison.cargo,target=/var/cache/cargo \
    --mount=type=cache,id=bench-fullstack-axum-maud.target,target=/src/target,sharing=locked \
    find . -name target -prune -o -type f -exec touch {} + \
    && cargo build --release --locked && mkdir -p /out && cp target/release/item-page-axum-maud /out/server

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
COPY static /app/static
ADD --checksum=sha256:fd25ba3fe5e44768756f23862a6daa4f928192199a121e825e882e719bc8aabd https://unpkg.com/htmx.org@4.0.2/dist/htmx.min.js /app/static/htmx.min.js
COPY --from=build /out/server /app/server
ENV PORT=8080
EXPOSE 8080
CMD ["/app/server"]
