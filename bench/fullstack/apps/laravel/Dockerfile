# Laravel Octane on FrankenPHP: the app boots once per worker and stays in memory.
FROM dunglas/frankenphp:1.14.3-php8.6-trixie@sha256:277a8773f66749cf56f64d645ac9277797dd9c7c7cc728f4c66eee5bc860143e AS php-tools
# This FrankenPHP base omits mbstring; the Laravel lock requires it.
# uv: Reverb's event loop on libuv, which is not limited to 1,024 sockets as stream_select is.
# The base has no PEAR, which uv's PECL build needs. install-php-extensions would download the
# unpinned PEAR installer from pear.php.net, which has served it empty, so install a pinned one.
RUN curl -fsSLo /tmp/install-pear.phar https://raw.githubusercontent.com/pear/pearweb_phars/72aa5f771f56aaf826641b21159453f993e44450/install-pear-nozlib.phar \
  && echo "a71349da29f1a6e3f0792695b167e582375a93c70c0e9d35e7c4675697c5f039  /tmp/install-pear.phar" | sha256sum -c - \
  && php -n -dshort_open_tag=0 -dopen_basedir= -derror_reporting=1803 -dmemory_limit=-1 /tmp/install-pear.phar \
    -d "$(php-config --prefix)/lib/php" -b "$(php-config --prefix)/bin" >/dev/null \
  && rm /tmp/install-pear.phar \
  && install-php-extensions mbstring pcntl intl zip opcache uv-0.3.1 >/dev/null \
  && cp "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini"
COPY --from=composer:2.11.4@sha256:872f2298b722b665f5f3e6d8589d77fdc37f509da946e6835e59d08b86d0f9d6 /usr/bin/composer /usr/bin/composer

# Rebuild only the benchmark's Livewire browser assets from the Composer release.
FROM node:26.15.1-trixie@sha256:92161bd46fb90ae229ff170d73c37f231bb152f52d2264b72b8ac5d00c760f21 AS livewire-assets
WORKDIR /livewire
RUN git init -q \
  && git fetch --no-tags --depth=1 https://github.com/livewire/livewire.git bc405ddd36eea5f08a60113ea79d3030ba3b9911 \
  && git checkout --detach FETCH_HEAD \
  && test "$(git rev-parse HEAD)" = bc405ddd36eea5f08a60113ea79d3030ba3b9911 \
  && npm ci --ignore-scripts --no-audit --no-fund
COPY livewire-retirement.patch alpine-focus-retirement.patch /tmp/
RUN printf '%s  %s\n' 6028439171d65ebd8cc7e9bcd76c7805dac955490002ee24141f72b0a83c78dd \
    node_modules/@alpinejs/focus/dist/module.esm.js | sha256sum -c - \
  && git apply /tmp/livewire-retirement.patch /tmp/alpine-focus-retirement.patch \
  && npm run build \
  && printf '%s  %s\n' \
    45b49afeee8b5ed9b645ee8f3fc2b49ebcaebbbdfd4ec8320d2f143d08bd3a42 dist/livewire.min.js \
    58c9522d40a5d1ffbbbeab090f36e137f2ebd9b6bfee25bcdc6b246595ad1fa4 dist/livewire.min.js.map | sha256sum -c - \
  && printf '%s\n' '{"/livewire.js":"45b49afe"}' > dist/manifest.json

# The app image and the standalone build recipe use the same toolchain and pinned assets.
FROM php-tools AS tools
COPY --from=livewire-assets /livewire/dist/livewire.min.js /livewire/dist/livewire.min.js.map /livewire/dist/manifest.json /opt/livewire-assets/

FROM tools
WORKDIR /app
COPY composer.json composer.lock ./
RUN composer install --no-dev --no-interaction --no-scripts --no-autoloader --prefer-dist -q \
  && printf '%s  %s\n' 4504984c46e4c108993d7ec8da3383c952c95b2258c1c8356d8b16804530a01f \
    vendor/livewire/livewire/dist/livewire.min.js | sha256sum -c - \
  && cp /opt/livewire-assets/livewire.min.js /opt/livewire-assets/livewire.min.js.map \
    /opt/livewire-assets/manifest.json vendor/livewire/livewire/dist/
COPY . .
RUN cp .env.example .env && composer dump-autoload --optimize --no-dev -q \
  && php artisan key:generate --force -q && php artisan package:discover -q \
  && php artisan octane:install --server=frankenphp -n -q \
  && php artisan route:cache -q && php artisan view:cache -q
EXPOSE 8080
# Two workers for the one CPU the app gets, set explicitly: "auto" is worked out from the CPUs
# the process sees, which a CPU quota (docker --cpus) does not change.
CMD ["php", "artisan", "octane:frankenphp", "--host=0.0.0.0", "--port=8080", "--workers=2"]
