-- Миграция 029: стрик входов, витрина профиля.

-- Стрик ежедневных входов (награда по дню стрика, день ≥7 = максимум)
ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS streak_days INTEGER NOT NULL DEFAULT 0;
ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS last_streak_at TIMESTAMPTZ;

COMMENT ON COLUMN user_profiles.streak_days IS 'Текущий стрик входов (сбрасывается при пропуске дня)';
COMMENT ON COLUMN user_profiles.last_streak_at IS 'Когда последний раз забирал награду стрика';

-- Витрина: предмет, который игрок показывает в своём профиле
ALTER TABLE user_profiles ADD COLUMN IF NOT EXISTS showcase_instance_id UUID REFERENCES item_instances(id) ON DELETE SET NULL;

COMMENT ON COLUMN user_profiles.showcase_instance_id IS 'Экземпляр предмета на витрине профиля';
