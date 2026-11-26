-- Миграция 027: время в игре. total_seconds копится по пингам присутствия,
-- за один пинг учитывается не больше 600 секунд — простой не раздувает счётчик.

ALTER TABLE users ADD COLUMN IF NOT EXISTS total_seconds BIGINT NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN IF NOT EXISTS last_seen_at TIMESTAMPTZ;

COMMENT ON COLUMN users.total_seconds IS 'Суммарное время в игре, секунды (пинги /presence, шаг ≤ 600 с)';
