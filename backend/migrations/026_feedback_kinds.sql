-- Миграция 026: типы обратной связи (баг / идея / жалоба / другое) — таблица та же.

ALTER TABLE bug_reports ADD COLUMN IF NOT EXISTS kind VARCHAR(16) NOT NULL DEFAULT 'bug';

COMMENT ON COLUMN bug_reports.kind IS 'Тип: bug | idea | complaint | other';
