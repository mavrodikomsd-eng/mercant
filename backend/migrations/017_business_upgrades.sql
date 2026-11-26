-- Миграция 017: улучшения предприятий

CREATE TABLE IF NOT EXISTS business_upgrades (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    business_id UUID NOT NULL REFERENCES businesses(id) ON DELETE CASCADE,
    type VARCHAR(64) NOT NULL,
    cost BIGINT NOT NULL,
    effect JSONB NOT NULL DEFAULT '{}',
    purchased_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_business_upgrades_business ON business_upgrades(business_id);
CREATE INDEX IF NOT EXISTS idx_business_upgrades_type ON business_upgrades(type);

COMMENT ON TABLE business_upgrades IS 'Улучшения предприятий';
COMMENT ON COLUMN business_upgrades.type IS 'Тип улучшения (income, efficiency, capacity, maintenance и т.д.)';
COMMENT ON COLUMN business_upgrades.cost IS 'Стоимость улучшения в CR';
COMMENT ON COLUMN business_upgrades.effect IS 'Эффект улучшения в формате JSONB';
