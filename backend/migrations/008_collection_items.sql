-- Миграция 008: состав коллекции
-- Связывает коллекцию с предметами, входящими в её состав.

CREATE TABLE IF NOT EXISTS collection_items (
    collection_id UUID NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    item_id UUID NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    is_required BOOLEAN NOT NULL DEFAULT true,
    sort_order INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (collection_id, item_id)
);

CREATE INDEX IF NOT EXISTS idx_collection_items_collection ON collection_items(collection_id);
CREATE INDEX IF NOT EXISTS idx_collection_items_item ON collection_items(item_id);

COMMENT ON TABLE collection_items IS 'Состав коллекции: какие предметы входят в какую коллекцию';
COMMENT ON COLUMN collection_items.is_required IS 'Обязательный ли предмет для завершения коллекции';
