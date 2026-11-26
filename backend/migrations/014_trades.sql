-- Миграция 014: обмены между игроками
-- Игроки могут обмениваться предметами и CR напрямую.

CREATE TABLE IF NOT EXISTS trades (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    initiator_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    partner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status VARCHAR(32) NOT NULL DEFAULT 'pending', -- pending, accepted, rejected, cancelled, completed
    cr_from_initiator BIGINT NOT NULL DEFAULT 0,
    cr_from_partner BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now(),
    completed_at TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_trades_initiator ON trades(initiator_id);
CREATE INDEX IF NOT EXISTS idx_trades_partner ON trades(partner_id);
CREATE INDEX IF NOT EXISTS idx_trades_status ON trades(status);
CREATE INDEX IF NOT EXISTS idx_trades_created_at ON trades(created_at);

COMMENT ON TABLE trades IS 'Обмены предметами и CR между игроками';
COMMENT ON COLUMN trades.status IS 'Статус обмена: pending, accepted, rejected, cancelled, completed';
