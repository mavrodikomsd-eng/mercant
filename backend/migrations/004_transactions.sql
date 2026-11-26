-- Миграция 004: журнал финансовых операций
-- Неизменяемый журнал. Только вставка. Источник истины для истории денежных операций.
-- Поддерживает идемпотентность через idempotency_key.

CREATE TABLE IF NOT EXISTS transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    type VARCHAR(32) NOT NULL,
    amount BIGINT NOT NULL,
    balance_after BIGINT NOT NULL,
    idempotency_key UUID UNIQUE,
    reference_type VARCHAR(32),
    reference_id UUID,
    description TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_transactions_user_id ON transactions(user_id);
CREATE INDEX IF NOT EXISTS idx_transactions_created_at ON transactions(created_at);
CREATE INDEX IF NOT EXISTS idx_transactions_idempotency_key ON transactions(idempotency_key);

COMMENT ON TABLE transactions IS 'Журнал финансовых операций (неизменяемый, только вставка)';
COMMENT ON COLUMN transactions.type IS 'Тип операции: purchase, sale, transfer_in, transfer_out, quest_reward, achievement_reward, admin_bonus, maintenance, commission';
COMMENT ON COLUMN transactions.amount IS 'Сумма операции (положительная — начисление, отрицательная — списание)';
COMMENT ON COLUMN transactions.balance_after IS 'Баланс пользователя после операции';
COMMENT ON COLUMN transactions.idempotency_key IS 'Ключ идемпотентности для защиты от повторного выполнения';
