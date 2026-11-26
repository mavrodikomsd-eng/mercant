-- Миграция 030: Premium-подписка за звёзды.
-- premium_until = null → нет премиума; дата → активен до неё; 'infinity' → навсегда.

ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS premium_until TIMESTAMPTZ;

COMMENT ON COLUMN user_profiles.premium_until IS 'Premium активен до этой даты (null = нет, infinity = навсегда)';
