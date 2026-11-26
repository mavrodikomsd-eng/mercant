-- Миграция 006: экземпляры предметов
-- Единственный источник истины для владения предметами.
-- Каждый экземпляр принадлежит только одному владельцу одновременно.

CREATE TABLE IF NOT EXISTS item_instances (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    item_id UUID NOT NULL REFERENCES items(id),
    owner_id UUID NOT NULL REFERENCES users(id),
    condition VARCHAR(32) NOT NULL DEFAULT 'mint',
    acquired_at TIMESTAMP NOT NULL DEFAULT now(),
    acquired_from VARCHAR(128) NOT NULL DEFAULT 'unknown',
    price_paid BIGINT,
    is_listed BOOLEAN NOT NULL DEFAULT false,
    listing_id UUID, -- ссылка на marketplace_listings (когда выставлен на рынок)
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_item_instances_owner_id ON item_instances(owner_id);
CREATE INDEX IF NOT EXISTS idx_item_instances_item_id ON item_instances(item_id);
CREATE INDEX IF NOT EXISTS idx_item_instances_is_listed ON item_instances(is_listed);
CREATE INDEX IF NOT EXISTS idx_item_instances_listing_id ON item_instances(listing_id);
CREATE INDEX IF NOT EXISTS idx_item_instances_owner_item ON item_instances(owner_id, item_id);

COMMENT ON TABLE item_instances IS 'Экземпляры предметов — единственный источник истины для владения';
COMMENT ON COLUMN item_instances.owner_id IS 'Текущий владелец экземпляра';
COMMENT ON COLUMN item_instances.is_listed IS 'Выставлен ли экземпляр на рынок';
COMMENT ON COLUMN item_instances.listing_id IS 'Ссылка на активное объявление на рынке';
