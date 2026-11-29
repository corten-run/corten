# Native AOT needs clang and zlib to link; the result runs on runtime-deps (no .NET runtime).
FROM mcr.microsoft.com/dotnet/sdk:11.0.100 AS build
# Keep Ubuntu's signed pockets and keyring, but use the mirror reachable in hosted builds.
RUN sed -Ei 's#^URIs: http://(archive|security)\.ubuntu\.com/ubuntu/$#URIs: https://azure.archive.ubuntu.com/ubuntu/#' /etc/apt/sources.list.d/ubuntu.sources \
    && targets="$(apt-get --print-uris update)" \
    && { printf '%s\n' "$targets" | awk -F"'" '$2 ~ /\/dists\/resolute(-updates|-backports|-security)?\/InRelease$/ { n++; if ($2 !~ /^https:\/\/azure\.archive\.ubuntu\.com\/ubuntu\//) bad=1 } END { exit (bad || n != 4) }' \
         || { echo 'Unexpected Ubuntu package source in Native AOT builder' >&2; exit 1; }; } \
    && apt-get update --error-on=any \
    && apt-get install -y --no-install-recommends clang zlib1g-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY ItemJson.csproj ./
RUN dotnet restore -r linux-x64
COPY . .
RUN dotnet publish -c Release -r linux-x64 -o /out --no-restore

FROM mcr.microsoft.com/dotnet/runtime-deps:11.0.0
WORKDIR /app
COPY --from=build /out/ItemJson ./
ENV ASPNETCORE_HTTP_PORTS=8080
EXPOSE 8080
ENTRYPOINT ["/app/ItemJson"]
