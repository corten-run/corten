# The toolchain alone, which bench/fullstack/build.mjs builds the app with.
FROM golang:1.27.5-alpine3.25@sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa AS tools
WORKDIR /src
# The templ CLI at the same version as the templ module in go.mod; it writes the *_templ.go files.
RUN go install github.com/a-h/templ/cmd/templ@v0.3.1118

FROM tools AS build
COPY go.mod go.sum ./
RUN go mod download
COPY . .
RUN templ generate && CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/itempage .

# Debian, as the other apps: cold-start.mjs reads `date +%s%N`, which Alpine's busybox lacks.
FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
WORKDIR /app
COPY --from=build /out/itempage ./
COPY static ./static
ADD --chmod=644 --checksum=sha256:fd25ba3fe5e44768756f23862a6daa4f928192199a121e825e882e719bc8aabd https://unpkg.com/htmx.org@4.0.2/dist/htmx.min.js static/htmx.min.js
# Public assets must remain readable/traversable after a private-umask checkout.
RUN chmod -R a+rX /app/static
ENV GIN_MODE=release PORT=8080
EXPOSE 8080
USER nobody
ENTRYPOINT ["/app/itempage"]
