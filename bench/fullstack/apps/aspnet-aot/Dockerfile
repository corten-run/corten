# Native AOT needs clang and zlib to link; the result runs on runtime-deps (no .NET runtime).
FROM mcr.microsoft.com/dotnet/sdk:11.0.101@sha256:6a14ece77c00a311b43289dd63ba7ae5aec70242374648fb9c32e629a1434f7d AS build
COPY apt-update.sh /tmp/update-apt.sh
# Keep Ubuntu's signed pockets and keyring, but use the mirror reachable in hosted builds.
RUN sed -Ei 's#^URIs: http://(archive|security)\.ubuntu\.com/ubuntu/$#URIs: https://azure.archive.ubuntu.com/ubuntu/#' /etc/apt/sources.list.d/ubuntu.sources \
    && targets="$(apt-get --print-uris update)" \
    && { printf '%s\n' "$targets" | awk -F"'" '\
         BEGIN { n=split("resolute resolute-updates resolute-backports resolute-security", suites, " ") } \
         $2 ~ /\/(InRelease|Release(\.gpg)?)$/ { seen[$2]++ } \
         END { for (i=1; i<=n; i++) { uri="https://azure.archive.ubuntu.com/ubuntu/dists/" suites[i] "/InRelease"; \
                 if (seen[uri] != 1) exit 1; delete seen[uri] }; for (uri in seen) exit 1 }' \
         || { echo 'Unexpected Ubuntu package source in Native AOT builder' >&2; exit 1; }; } \
    && sh /tmp/update-apt.sh \
    && apt-get install -y --no-install-recommends clang zlib1g-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY ItemJson.csproj ./
RUN dotnet restore -r linux-x64
COPY . .
RUN dotnet publish -c Release -r linux-x64 -o /out --no-restore \
    && dotnet --version > /out/dotnet-sdk-version.txt

FROM mcr.microsoft.com/dotnet/runtime-deps:11.0.1@sha256:e774335391e7f308817411c09dc2066faf8de8250b1a2ee9cd6611024e366e71
WORKDIR /app
COPY --from=build /out/ItemJson /out/dotnet-sdk-version.txt ./
RUN --mount=type=bind,from=build,source=/out/dotnet-sdk-version.txt,target=/tmp/builder-sdk \
    test -s /tmp/builder-sdk && cmp -s /tmp/builder-sdk /app/dotnet-sdk-version.txt
ENV ASPNETCORE_HTTP_PORTS=8080
EXPOSE 8080
ENTRYPOINT ["/app/ItemJson"]
