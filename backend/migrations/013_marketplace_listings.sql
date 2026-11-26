-- Миграция 013: объявления на пользовательском рынке
-- Игроки могут выставлять предметы на продажу другим игрокам.

CREATE TABLE IF NOT EXISTS marketplace_listings (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    seller_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    item_instance_id UUID NOT NULL REFERENCES item_instances(id),
    price BIGINT NOT NULL,
    commission BIGINT NOT NULL DEFAULT 0, -- комиссия рынка, рассчитывается сервером
    status VARCHAR(32) NOT NULL DEFAULT 'active', -- active, sold, cancelled, expired
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    sold_at TIMESTAMP,
    buyer_id UUID REFERENCES users(id)
);

CREATE INDEX IF NOT EXISTS idx_marketplace_listings_seller ON marketplace_listings(seller_id);
CREATE INDEX IF NOT EXISTS idx_marketplace_listings_status ON marketplace_listings(status);
CREATE UNIQUE INDEX IF NOT EXISTS idx_marketplace_listings_item_instance ON marketplace_listings(item_instance_id);
CREATE INDEX IF NOT EXISTS idx_marketplace_listings_created_at ON marketplace_listings(created_at);
CREATE INDEX IF NOT EXISTS idx_marketplace_listings_price ON marketplace_listings(price);

COMMENT ON TABLE marketplace_listings IS 'Объявления на пользовательском рынке';
COMMENT ON COLUMN marketplace_listings.status IS 'Статус объявления: active, sold, cancelled, expired';
COMMENT ON COLUMN marketplace_listings.commission IS 'Комиссия рынка с продажи (рассчитывается сервером)';
COMMENT ON COLUMN marketplace_listings.item_instance_id IS 'Один активный экземпляр не может быть в двух объявлениях одновременно';
