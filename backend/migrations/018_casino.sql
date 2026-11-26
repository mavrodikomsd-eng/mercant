-- Миграция 018: казино (серверно-авторитетное).
-- RNG и расчёт выигрышей только на сервере; клиент лишь анимирует результат.

CREATE TABLE IF NOT EXISTS casino_rounds (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind VARCHAR(16) NOT NULL,                 -- crash | case
    bet BIGINT NOT NULL DEFAULT 0,             -- ставка/цена кейса
    crash_at DOUBLE PRECISION,                   -- точка краша (только для kind=crash)
    status VARCHAR(16) NOT NULL DEFAULT 'active', -- active | cashout | lost | finished
    multiplier DOUBLE PRECISION,                 -- итоговый множитель
    payout BIGINT NOT NULL DEFAULT 0,          -- выплата CR (0 при проигрыше)
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_casino_rounds_user ON casino_rounds(user_id);
CREATE INDEX IF NOT EXISTS idx_casino_rounds_user_active
    ON casino_rounds(user_id, status) WHERE status = 'active';

COMMENT ON TABLE casino_rounds IS 'Раунды казино: точка краша и награды определяются сервером до начала раунда';
