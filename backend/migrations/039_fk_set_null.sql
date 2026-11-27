-- Миграция 039: разрешаем удаление item_instances при продаже NPC / крафте / контрактах,
-- сохраняя историю в marketplace_listings и trade_items через ON DELETE SET NULL.

ALTER TABLE marketplace_listings ALTER COLUMN item_instance_id DROP NOT NULL;
ALTER TABLE marketplace_listings DROP CONSTRAINT IF EXISTS marketplace_listings_item_instance_id_fkey;
ALTER TABLE marketplace_listings
    ADD CONSTRAINT marketplace_listings_item_instance_id_fkey
    FOREIGN KEY (item_instance_id) REFERENCES item_instances(id) ON DELETE SET NULL;

ALTER TABLE trade_items ALTER COLUMN item_instance_id DROP NOT NULL;
ALTER TABLE trade_items DROP CONSTRAINT IF EXISTS trade_items_item_instance_id_fkey;
ALTER TABLE trade_items
    ADD CONSTRAINT trade_items_item_instance_id_fkey
    FOREIGN KEY (item_instance_id) REFERENCES item_instances(id) ON DELETE SET NULL;
