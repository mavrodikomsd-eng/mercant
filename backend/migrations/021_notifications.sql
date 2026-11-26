-- Миграция 021: уведомления и настройки уведомлений (таблицы, на которые ссылается сервис).

CREATE TABLE IF NOT EXISTS notifications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    type VARCHAR(32) NOT NULL DEFAULT 'system', -- system | purchase | trade | event | achievement | feedback
    title VARCHAR(256) NOT NULL,
    message TEXT NOT NULL,
    data JSONB DEFAULT '{}',
    is_read BOOLEAN NOT NULL DEFAULT false,
    sent_via_bot BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_notifications_user ON notifications(user_id, created_at);

CREATE TABLE IF NOT EXISTS user_settings (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    notifications_trades BOOLEAN NOT NULL DEFAULT true,
    notifications_exchanges BOOLEAN NOT NULL DEFAULT true,
    notifications_purchases BOOLEAN NOT NULL DEFAULT true,
    notifications_system BOOLEAN NOT NULL DEFAULT true,
    notifications_events BOOLEAN NOT NULL DEFAULT true,
    notifications_feedback BOOLEAN NOT NULL DEFAULT true
);

COMMENT ON TABLE notifications IS 'Уведомления игроков (дублируются ботом при sent_via_bot)';
COMMENT ON TABLE user_settings IS 'Настройки уведомлений игрока';
