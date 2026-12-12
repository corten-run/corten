FROM dunglas/frankenphp:1.14.1-php8.6-trixie@sha256:73beb7cdadacdd8bfd1872de5c73ae8c7511a75fd07d98127ec1ac1a4560e9fe AS tools
# This FrankenPHP base omits mbstring; the Laravel lock requires it.
RUN install-php-extensions mbstring pcntl intl zip opcache uv >/dev/null \
  && cp "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini"
COPY --from=composer:2.11.3@sha256:5b2137f112f939a92788ceb5e55f54859d9dbf467a44037cf7760bdda949f365 /usr/bin/composer /usr/bin/composer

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
