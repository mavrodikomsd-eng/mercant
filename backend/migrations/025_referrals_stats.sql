-- Миграция 025: реферальная система + счётчики действий для достижений.

ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS referrer_id UUID REFERENCES users(id);
ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS ref_earned_cr BIGINT NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS user_stats (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key VARCHAR(64) NOT NULL,
    value BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, key)
);

COMMENT ON COLUMN user_profiles.referrer_id IS 'Кто пригласил этого игрока (внутренний UUID)';
COMMENT ON TABLE user_stats IS 'Счётчики действий игрока для достижений';
