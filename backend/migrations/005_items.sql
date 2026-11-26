-- Миграция 005: определения предметов (каталог)
-- Источник истины для типов предметов. Разделено от экземпляров (item_instances).

CREATE TABLE IF NOT EXISTS items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id UUID, -- ссылка на item_categories (добавится в следующей миграции при необходимости)
    name VARCHAR(256) NOT NULL,
    description TEXT,
    rarity VARCHAR(32) NOT NULL DEFAULT 'common',
    base_price BIGINT NOT NULL DEFAULT 0, -- ориентир, не равна окончательной цене
    image_url VARCHAR(512),
    collection_id UUID, -- ссылка на collections (опционально)
    origin VARCHAR(128), -- происхождение предмета
    attributes JSONB DEFAULT '{}', -- дополнительные атрибуты предмета
    is_tradable BOOLEAN NOT NULL DEFAULT true,
    is_sellable_to_npc BOOLEAN NOT NULL DEFAULT true,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_items_rarity ON items(rarity);
CREATE INDEX IF NOT EXISTS idx_items_category ON items(category_id);
CREATE INDEX IF NOT EXISTS idx_items_collection ON items(collection_id);
CREATE INDEX IF NOT EXISTS idx_items_is_active ON items(is_active);
CREATE INDEX IF NOT EXISTS idx_items_is_tradable ON items(is_tradable);

COMMENT ON TABLE items IS 'Определения предметов (каталог, не экземпляры)';
COMMENT ON COLUMN items.base_price IS 'Базовая стоимость в CR — ориентир, не равна окончательной цене (редкость не равна цене)';
COMMENT ON COLUMN items.rarity IS 'Редкость предмета (common, uncommon, rare, epic, legendary и т.д.)';
COMMENT ON COLUMN items.attributes IS 'Дополнительные атрибуты предмета в формате JSONB';
