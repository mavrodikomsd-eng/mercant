-- Миграция 009: прогресс пользователя в коллекциях
-- Отслеживает, какие предметы коллекции собрал пользователь.

CREATE TABLE IF NOT EXISTS user_collections (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    collection_id UUID NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    items_collected INTEGER NOT NULL DEFAULT 0,
    items_total INTEGER NOT NULL DEFAULT 0,
    is_completed BOOLEAN NOT NULL DEFAULT false,
    completed_at TIMESTAMP,
    reward_claimed BOOLEAN NOT NULL DEFAULT false,
    PRIMARY KEY (user_id, collection_id)
);

CREATE INDEX IF NOT EXISTS idx_user_collections_user ON user_collections(user_id);
CREATE INDEX IF NOT EXISTS idx_user_collections_completed ON user_collections(is_completed);

COMMENT ON TABLE user_collections IS 'Прогресс пользователя в сборе коллекций';
COMMENT ON COLUMN user_collections.items_collected IS 'Количество собранных предметов из коллекции';
COMMENT ON COLUMN user_collections.items_total IS 'Общее количество предметов в коллекции';
COMMENT ON COLUMN user_collections.reward_claimed IS 'Получена ли награда за завершение коллекции';
