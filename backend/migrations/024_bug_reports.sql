-- Миграция 024: баг-баунти — отчёты игроков об ошибках с наградой по решению владельца.

CREATE TABLE IF NOT EXISTS bug_reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    description TEXT NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'new', -- new | approved | rewarded | rejected
    reward_cr BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_bug_reports_status ON bug_reports(status, created_at);

COMMENT ON TABLE bug_reports IS 'Отчёты игроков об ошибках; награда CR только после подтверждения владельцем';
