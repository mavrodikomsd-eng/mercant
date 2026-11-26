-- Миграция 022: ежедневный бесплатный дроп предмета (раз в 24 часа).

ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS last_daily_at TIMESTAMPTZ;

COMMENT ON COLUMN user_profiles.last_daily_at IS 'Когда игрок последний раз забирал ежедневный дроп';
