-- Миграция 003: балансы пользователей
-- Единственный источник истины для игровой валюты CR. Хранится целочисленно.

CREATE TABLE IF NOT EXISTS balances (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    cr BIGINT NOT NULL DEFAULT 0,
    CONSTRAINT cr_non_negative CHECK (cr >= 0),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

COMMENT ON TABLE balances IS 'Балансы игроков (CR — главная игровая валюта)';
COMMENT ON COLUMN balances.cr IS 'Количество Credits (целочисленно, не может быть отрицательным)';
