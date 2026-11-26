-- Миграция 007: коллекции
-- Коллекции объединяют тематически связанные предметы.

CREATE TABLE IF NOT EXISTS collections (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(256) NOT NULL,
    description TEXT,
    image_url VARCHAR(512),
    reward_cr BIGINT NOT NULL DEFAULT 0,
    reward_xp BIGINT NOT NULL DEFAULT 0,
    reward_item_id UUID REFERENCES items(id),
    reward_special TEXT,
    is_permanent BOOLEAN NOT NULL DEFAULT true,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_collections_is_permanent ON collections(is_permanent);
CREATE INDEX IF NOT EXISTS idx_collections_is_active ON collections(is_active);
CREATE INDEX IF NOT EXISTS idx_collections_sort_order ON collections(sort_order);

COMMENT ON TABLE collections IS 'Коллекции — тематически связанные предметы';
COMMENT ON COLUMN collections.reward_cr IS 'Награда CR за завершение коллекции';
COMMENT ON COLUMN collections.reward_xp IS 'Награда XP за завершение коллекции';
COMMENT ON COLUMN collections.is_permanent IS 'Коллекция постоянная (не сезонная)';
