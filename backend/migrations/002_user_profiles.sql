-- Миграция 002: профили пользователей
-- Один профиль на пользователя. Содержит уровень, опыт, репутацию и настройки приватности.

CREATE TABLE IF NOT EXISTS user_profiles (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    avatar_url VARCHAR(512),
    bio TEXT,
    level INTEGER NOT NULL DEFAULT 1,
    xp BIGINT NOT NULL DEFAULT 0,
    rep BIGINT NOT NULL DEFAULT 0,
    is_public BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMP NOT NULL DEFAULT now(),
    updated_at TIMESTAMP NOT NULL DEFAULT now()
);

COMMENT ON TABLE user_profiles IS 'Публичные профили игроков (уровень, XP, REP, приватность)';
COMMENT ON COLUMN user_profiles.level IS 'Уровень игрока (не даёт существенных экономических преимуществ)';
COMMENT ON COLUMN user_profiles.xp IS 'Опыт, начисляется только за задания, достижения, события';
COMMENT ON COLUMN user_profiles.rep IS 'Репутация игрока';
