# syntax=docker/dockerfile:1
# Core API (16.03). Build từ thư mục gốc repo vì image phải mang theo contracts/:
#   docker build -f services/core-api/Dockerfile --target production -t live-quiz-core-api .
# Một image chạy ba vai trò: web (mặc định), `php artisan schedule:work`, `php artisan migrate --force`.
# Image không chứa secret; mọi cấu hình đến từ biến môi trường.

FROM php:8.3-apache-bookworm AS base
RUN apt-get update \
    && apt-get install -y --no-install-recommends libpq-dev \
    && docker-php-ext-install -j"$(nproc)" opcache pcntl pdo_pgsql \
    && rm -rf /var/lib/apt/lists/*
RUN mv "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini"
COPY services/core-api/docker/php.ini "$PHP_INI_DIR/conf.d/zz-core-api.ini"
COPY services/core-api/docker/apache.conf /etc/apache2/sites-available/000-default.conf
COPY services/core-api/docker/ports.conf /etc/apache2/ports.conf
WORKDIR /srv/services/core-api
ENV CORE_CONTRACTS_PATH=/srv/contracts \
    LOG_CHANNEL=stderr \
    LOG_STDERR_FORMATTER=Monolog\\Formatter\\JsonFormatter
EXPOSE 8080

FROM base AS source
RUN apt-get update && apt-get install -y --no-install-recommends unzip && rm -rf /var/lib/apt/lists/*
COPY --from=composer:2 /usr/bin/composer /usr/local/bin/composer
ENV COMPOSER_ALLOW_SUPERUSER=1
COPY services/core-api/composer.json services/core-api/composer.lock ./
RUN composer install --no-dev --no-scripts --no-autoloader --no-interaction --no-progress
COPY services/core-api/ ./
COPY contracts/json-schema/ /srv/contracts/json-schema/

FROM source AS source-production
RUN composer dump-autoload --no-dev --optimize && php artisan route:cache

# Seeder local dùng faker (dev dependency), nên image local cài thêm nhóm dev.
FROM source AS source-local
RUN composer install --no-scripts --no-interaction --no-progress && php artisan package:discover

FROM base AS local
COPY --from=source-local /srv /srv
RUN chown -R www-data:www-data storage bootstrap/cache
USER www-data

FROM base AS production
COPY --from=source-production /srv /srv
RUN chown -R www-data:www-data storage bootstrap/cache
ENV APP_ENV=production APP_DEBUG=false
USER www-data
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
    CMD ["php", "-r", "exit(@file_get_contents('http://127.0.0.1:8080/up') === false ? 1 : 0);"]
