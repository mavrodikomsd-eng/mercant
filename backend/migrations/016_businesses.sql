-- Миграция 016: предприятия
-- Получение: покупка готового или строительство с нуля.
-- Полу-пассивная модель: доход рассчитывается сервером через игровые интервалы.

CREATE TABLE IF NOT EXISTS businesses (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    type VARCHAR(64) NOT NULL,
    name VARCHAR(256) NOT NULL,
    level INTEGER NOT NULL DEFAULT 1,
    income_per_interval BIGINT NOT NULL DEFAULT 0,
    expenses_per_interval BIGINT NOT NULL DEFAULT 0,
    capacity INTEGER NOT NULL DEFAULT 0,
    efficiency INTEGER NOT NULL DEFAULT 100,
    last_calculated_at TIMESTAMP,
    accumulated_income BIGINT NOT NULL DEFAULT 0,
    max_accumulated_income BIGINT NOT NULL DEFAULT 1000,
    state VARCHAR(32) NOT NULL DEFAULT 'active', -- active, idle, maintenance, bankrupt
    purchased_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_businesses_owner ON businesses(owner_id);
CREATE INDEX IF NOT EXISTS idx_businesses_type ON businesses(type);
CREATE INDEX IF NOT EXISTS idx_businesses_state ON businesses(state);
CREATE INDEX IF NOT EXISTS idx_businesses_last_calculated ON businesses(last_calculated_at);

COMMENT ON TABLE businesses IS 'Предприятия игроков (полу-пассивный доход)';
COMMENT ON COLUMN businesses.type IS 'Тип предприятия: shop, warehouse, production, transport, tech, realty, finance';
COMMENT ON COLUMN businesses.income_per_interval IS 'Доход за игровой интервал (CR)';
COMMENT ON COLUMN businesses.expenses_per_interval IS 'Расходы за игровой интервал (CR)';
COMMENT ON COLUMN businesses.capacity IS 'Вместимость предприятия';
COMMENT ON COLUMN businesses.efficiency IS 'Эффективность предприятия (процент)';
COMMENT ON COLUMN businesses.accumulated_income IS 'Накопленный невостребованный доход';
COMMENT ON COLUMN businesses.max_accumulated_income IS 'Максимальный объём накопленного дохода';
COMMENT ON COLUMN businesses.state IS 'Состояние работы: active, idle, maintenance, bankrupt';
