-- Миграция 010: задания
-- Месячные долгосрочные задания (примерно 5-7 активных одновременно).

CREATE TABLE IF NOT EXISTS quests (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title VARCHAR(256) NOT NULL,
    description TEXT,
    type VARCHAR(64) NOT NULL,
    target_value BIGINT NOT NULL DEFAULT 0,
    reward_cr BIGINT NOT NULL DEFAULT 0,
    reward_xp BIGINT NOT NULL DEFAULT 0,
    reward_item_id UUID REFERENCES items(id),
    starts_at TIMESTAMP NOT NULL,
    ends_at TIMESTAMP NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_quests_is_active ON quests(is_active);
CREATE INDEX IF NOT EXISTS idx_quests_starts_at ON quests(starts_at);
CREATE INDEX IF NOT EXISTS idx_quests_ends_at ON quests(ends_at);
CREATE INDEX IF NOT EXISTS idx_quests_type ON quests(type);

COMMENT ON TABLE quests IS 'Задания — месячные долгосрочные задачи';
COMMENT ON COLUMN quests.type IS 'Тип задания (collection, trade, business, market и т.д.)';
COMMENT ON COLUMN quests.target_value IS 'Целевое значение задания';
