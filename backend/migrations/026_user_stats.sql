-- Миграция 026: счётчики действий игрока (для достижений и прогресса).

CREATE TABLE IF NOT EXISTS user_stats (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key VARCHAR(64) NOT NULL,
    value BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, key)
);

COMMENT ON TABLE user_stats IS 'Счётчики действий игрока: покупки, продажи, обмены, постройки';
