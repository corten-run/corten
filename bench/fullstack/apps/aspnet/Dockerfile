FROM mcr.microsoft.com/dotnet/sdk:11.0.101@sha256:d50f6bd1a60bcc7a16eb0ea542e5663a7ddba5308a35f106c53e5c4465873831 AS build
WORKDIR /src
COPY ItemPage.csproj ./
RUN dotnet restore
COPY . .
ADD --checksum=sha256:fd25ba3fe5e44768756f23862a6daa4f928192199a121e825e882e719bc8aabd https://unpkg.com/htmx.org@4.0.2/dist/htmx.min.js wwwroot/htmx.min.js
RUN dotnet publish -c Release -o /out --no-restore

FROM mcr.microsoft.com/dotnet/aspnet:11.0.1@sha256:7307feb1b08419ff3d001b9f0280fbc090f5ec31f8de3caddac5b460e9e284a9
WORKDIR /app
COPY --from=build /out ./
ENV ASPNETCORE_HTTP_PORTS=8080
EXPOSE 8080
ENTRYPOINT ["dotnet", "ItemPage.dll"]
