FROM elixir:1.20.5-otp-29@sha256:236299437b11381a951b01fb245507e3cd183e387b06096184aef3ded823b854 AS tools
WORKDIR /app
ENV ERL_FLAGS="+S 2:2 +SDcpu 1 +SDio 1" MIX_ENV=prod
RUN mix local.hex --force && mix local.rebar --force

FROM tools AS build
COPY mix.exs mix.lock ./
RUN mix deps.get --only prod
COPY config config
RUN mix deps.compile
COPY lib lib
COPY client.js ./
RUN mix compile --warnings-as-errors && mix esbuild.install --if-missing && mix esbuild native_live --minify && mix release \
    && elixir -e 'File.cp!(Path.join([to_string(:code.root_dir()), "releases", System.otp_release(), "OTP_VERSION"]), "_build/prod/rel/native_live/releases/OTP_VERSION")'
COPY test test

FROM debian:trixie-20261218-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends libstdc++6 openssl libncurses6 ca-certificates >/dev/null && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 10001 app
ENV ERL_FLAGS="+S 2:2 +SDcpu 1 +SDio 1" LANG=C.UTF-8 MIX_ENV=prod PHX_SERVER=true PORT=8080
WORKDIR /app
COPY --from=build --chown=app:app /app/_build/prod/rel/native_live ./
USER app
RUN --mount=type=bind,from=build,source=/app/_build/prod/rel/native_live/releases/OTP_VERSION,target=/tmp/builder-otp \
    test -s /tmp/builder-otp && cmp -s /tmp/builder-otp /app/releases/OTP_VERSION
EXPOSE 8080
CMD ["/app/bin/native_live", "start"]
