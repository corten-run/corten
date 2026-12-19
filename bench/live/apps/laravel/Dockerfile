FROM dunglas/frankenphp:1.14.1-php8.6-trixie@sha256:73beb7cdadacdd8bfd1872de5c73ae8c7511a75fd07d98127ec1ac1a4560e9fe AS tools
# This FrankenPHP base omits mbstring; the Laravel lock requires it.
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

FROM tools AS dependencies
WORKDIR /app
COPY composer.json composer.lock ./
RUN composer install --no-dev --no-interaction --no-scripts --no-autoloader --prefer-dist -q

FROM node:26.15.0-trixie-slim@sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818 AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --ignore-scripts --no-audit --no-fund
COPY client.js ./
COPY --from=dependencies /app/vendor/livewire/livewire/dist/livewire.esm.js vendor/livewire/livewire/dist/livewire.esm.js
RUN npm run build

FROM dependencies
COPY . .
COPY --from=assets /app/public/client.js public/client.js
RUN mkdir -p bootstrap/cache storage/framework/cache/data storage/framework/cache/locks storage/framework/sessions storage/framework/views storage/logs \
  && composer dump-autoload --optimize --no-dev --no-scripts -q \
  && php artisan package:discover -q \
  && php artisan octane:install --server=frankenphp -n -q
EXPOSE 8080
CMD ["/bin/sh", "/app/start.sh"]
