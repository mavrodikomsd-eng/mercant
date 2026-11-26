-- Миграция 011: определения достижений
-- Достижения выдаются за этапы развития. Четыре ступени: Бронза, Серебро, Золото, Платина.

CREATE TABLE IF NOT EXISTS achievements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title VARCHAR(256) NOT NULL,
    description TEXT,
    category VARCHAR(64) NOT NULL,
    max_tier INTEGER NOT NULL DEFAULT 4,
    tier_requirements JSONB NOT NULL DEFAULT '{}',
    reward_cr BIGINT NOT NULL DEFAULT 0,
    reward_xp BIGINT NOT NULL DEFAULT 0,
    is_hidden BOOLEAN NOT NULL DEFAULT false,
    is_active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_achievements_category ON achievements(category);
CREATE INDEX IF NOT EXISTS idx_achievements_is_hidden ON achievements(is_hidden);
CREATE INDEX IF NOT EXISTS idx_achievements_is_active ON achievements(is_active);

COMMENT ON TABLE achievements IS 'Определения достижений';
COMMENT ON COLUMN achievements.category IS 'Категория (capital, collections, businesses, trades, other)';
COMMENT ON COLUMN achievements.max_tier IS 'Максимальная ступень (4: бронза, серебро, золото, платина)';
COMMENT ON COLUMN achievements.tier_requirements IS 'Требования для каждой ступени в формате JSONB';
COMMENT ON COLUMN achievements.is_hidden IS 'Скрытое достижение (прогресс не показывается)';
