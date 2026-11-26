-- Миграция 012: получение достижений пользователем
-- Связывает пользователя с достижениями и отслеживает прогресс.

CREATE TABLE IF NOT EXISTS user_achievements (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    achievement_id UUID NOT NULL REFERENCES achievements(id) ON DELETE CASCADE,
    current_tier INTEGER NOT NULL DEFAULT 0,
    progress BIGINT NOT NULL DEFAULT 0,
    claimed_at TIMESTAMP,
    PRIMARY KEY (user_id, achievement_id)
);

CREATE INDEX IF NOT EXISTS idx_user_achievements_user ON user_achievements(user_id);
CREATE INDEX IF NOT EXISTS idx_user_achievements_tier ON user_achievements(current_tier);

COMMENT ON TABLE user_achievements IS 'Получение достижений пользователем';
COMMENT ON COLUMN user_achievements.current_tier IS 'Текущая ступень (0 = не получено)';
COMMENT ON COLUMN user_achievements.progress IS 'Текущий прогресс к следующей ступени';
COMMENT ON COLUMN user_achievements.claimed_at IS 'Дата получения награды';
