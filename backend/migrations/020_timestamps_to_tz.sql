-- Миграция 020: все naive TIMESTAMP → TIMESTAMPTZ.
-- Rust-модели (sqlx + chrono DateTime<Utc>) требуют TIMESTAMPTZ; значения интерпретируются как UTC.

DO $$
DECLARE r RECORD;
BEGIN
    FOR r IN
        SELECT table_name, column_name
        FROM information_schema.columns
        WHERE table_schema = 'public'
          AND data_type = 'timestamp without time zone'
          AND table_name NOT IN ('_sqlx_migrations')
    LOOP
        EXECUTE format(
            'ALTER TABLE %I ALTER COLUMN %I TYPE timestamptz USING %I AT TIME ZONE ''UTC''',
            r.table_name, r.column_name, r.column_name
        );
    END LOOP;
END $$;
