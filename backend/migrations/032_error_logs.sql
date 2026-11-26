-- Миграция 032: таблица логов ошибок для диагностики в админ-панели.

CREATE TABLE IF NOT EXISTS error_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source VARCHAR(32) NOT NULL, -- 'backend' | 'frontend' | 'bot'
    level VARCHAR(16) NOT NULL DEFAULT 'error',
    endpoint VARCHAR(256) NOT NULL DEFAULT '',
    status_code INTEGER,
    message TEXT NOT NULL,
    details TEXT NOT NULL DEFAULT '',
    telegram_id BIGINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_error_logs_created_at ON error_logs(created_at DESC);
