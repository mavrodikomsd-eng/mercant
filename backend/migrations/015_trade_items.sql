-- Миграция 015: предметы в обмене
-- Какая сторона предлагает какой предмет.

CREATE TABLE IF NOT EXISTS trade_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trade_id UUID NOT NULL REFERENCES trades(id) ON DELETE CASCADE,
    item_instance_id UUID NOT NULL REFERENCES item_instances(id),
    from_user_id UUID NOT NULL REFERENCES users(id),
    to_user_id UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_trade_items_trade ON trade_items(trade_id);
CREATE UNIQUE INDEX IF NOT EXISTS idx_trade_items_item_instance ON trade_items(item_instance_id);

COMMENT ON TABLE trade_items IS 'Предметы в обмене между игроками';
COMMENT ON COLUMN trade_items.item_instance_id IS 'Один экземпляр не может быть в двух обменах одновременно';
