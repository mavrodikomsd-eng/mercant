-- Миграция 001: таблица пользователей
-- Источник истины для аккаунтов игрока. Связан с Telegram через telegram_id.

CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    telegram_id BIGINT NOT NULL UNIQUE,
    username VARCHAR(64),
    first_name VARCHAR(128),
    language_code VARCHAR(8) NOT NULL DEFAULT 'ru',
    is_bot BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_users_telegram_id ON users(telegram_id);

COMMENT ON TABLE users IS 'Пользователи MERCANT (источник истины для аккаунтов)';
COMMENT ON COLUMN users.telegram_id IS 'ID пользователя в Telegram';
COMMENT ON COLUMN users.language_code IS 'Код языка интерфейса (ru-RU по умолчанию)';
