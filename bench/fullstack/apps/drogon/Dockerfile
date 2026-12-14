# syntax=docker/dockerfile:1
# The toolchain alone, which bench/fullstack/build.mjs builds the app with.
FROM debian:trixie-20261123@sha256:3cda3ca472ce45507a5109c6a3907093e24d9ae67d55954c9a07a45665dafba2 AS tools
# Drogon's build dependencies, as its install guide lists them for Debian.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates g++ cmake make git \
        libjsoncpp-dev uuid-dev zlib1g-dev libssl-dev libicu-dev \
    && rm -rf /var/lib/apt/lists/*

FROM tools AS build
# Drogon at the upstream commit that fixes HTTP response framing (drogonframework/drogon#2665,
# after v1.9.14; no release carries it yet), with trantor at the commit it pins, a Release build.
RUN git init --quiet /drogon \
    && git -C /drogon fetch --quiet --depth 1 https://github.com/drogonframework/drogon \
        571161281fb14bc583a33d84b527985cb7b084cf \
    && git -C /drogon checkout --quiet FETCH_HEAD \
    && git -C /drogon submodule update --quiet --init --depth 1 \
    && test "$(git -C /drogon rev-parse HEAD)" = 571161281fb14bc583a33d84b527985cb7b084cf \
    && test "$(git -C /drogon/trantor rev-parse HEAD)" = 350875b76576466a50383d379178c90001179a76 \
    && cmake -S /drogon -B /drogon/build -DCMAKE_BUILD_TYPE=Release \
        -DBUILD_EXAMPLES=OFF -DBUILD_ORM=OFF -DBUILD_TESTING=OFF \
    && cmake --build /drogon/build -j"$(nproc)" && cmake --install /drogon/build \
    && rm -rf /drogon
WORKDIR /src
COPY . .
ADD --checksum=sha256:a0abb04f2f45a1f89d1d4844023245537e5e6014c87b144553e0607b4cc32130 https://unpkg.com/htmx.org@4.0.1/dist/htmx.min.js static/htmx.min.js
RUN cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build -j"$(nproc)" \
    && mkdir -p /out && cp build/server /out/server && cp -r static /out/static \
    && chmod 644 /out/static/*

FROM debian:trixie-20261123-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
RUN apt-get update \
    && apt-get install -y --no-install-recommends libjsoncpp26 libssl3t64 libuuid1 zlib1g libicu76 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
# The server serves static/ from its working directory.
COPY --from=build /out/ /app/
ENV PORT=8080
EXPOSE 8080
CMD ["/app/server"]
