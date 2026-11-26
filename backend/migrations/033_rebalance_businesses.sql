-- Перебалансировка существующих предприятий: потолок 15 уровня и линейная формула без экспоненты.
UPDATE businesses
SET
    level = LEAST(GREATEST(level, 1), 15),
    income_per_interval = ROUND(
        (CASE type
            WHEN 'shop' THEN 95
            WHEN 'warehouse' THEN 110
            WHEN 'production' THEN 145
            WHEN 'finance' THEN 200
            ELSE 95
        END)::numeric * (1.0 + 0.30 * (LEAST(GREATEST(level, 1), 15) - 1))
    )::bigint,
    expenses_per_interval = ROUND(
        (CASE type
            WHEN 'shop' THEN 25
            WHEN 'warehouse' THEN 25
            WHEN 'production' THEN 40
            WHEN 'finance' THEN 60
            ELSE 25
        END)::numeric * (1.0 + 0.35 * (LEAST(GREATEST(level, 1), 15) - 1))
    )::bigint,
    max_accumulated_income = GREATEST(
        1,
        ROUND(
            (CASE type
                WHEN 'shop' THEN 95
                WHEN 'warehouse' THEN 110
                WHEN 'production' THEN 145
                WHEN 'finance' THEN 200
                ELSE 95
            END)::numeric * (1.0 + 0.30 * (LEAST(GREATEST(level, 1), 15) - 1))
        )::bigint
        - ROUND(
            (CASE type
                WHEN 'shop' THEN 25
                WHEN 'warehouse' THEN 25
                WHEN 'production' THEN 40
                WHEN 'finance' THEN 60
                ELSE 25
            END)::numeric * (1.0 + 0.35 * (LEAST(GREATEST(level, 1), 15) - 1))
        )::bigint
    ) * 10,
    accumulated_income = LEAST(
        accumulated_income,
        GREATEST(
            1,
            ROUND(
                (CASE type
                    WHEN 'shop' THEN 95
                    WHEN 'warehouse' THEN 110
                    WHEN 'production' THEN 145
                    WHEN 'finance' THEN 200
                    ELSE 95
                END)::numeric * (1.0 + 0.30 * (LEAST(GREATEST(level, 1), 15) - 1))
            )::bigint
            - ROUND(
                (CASE type
                    WHEN 'shop' THEN 25
                    WHEN 'warehouse' THEN 25
                    WHEN 'production' THEN 40
                    WHEN 'finance' THEN 60
                    ELSE 25
                END)::numeric * (1.0 + 0.35 * (LEAST(GREATEST(level, 1), 15) - 1))
            )::bigint
        ) * 10
    ),
    updated_at = now();
