-- Миграция 037: NPC-торговцы для рыночной активности.
-- Создаём 5 NPC-пользователей с уникальными telegram_id (отрицательные, чтобы не конфликтовать),
-- балансами, профилями и стартовым инвентарём. Бэкенд-крон будет ротировать их объявления.

-- NPC-торговцы
INSERT INTO users (telegram_id, username, first_name, is_bot, language_code)
SELECT v.tg_id, v.uname, v.fname, true, 'ru'
FROM (VALUES
    (-100001, 'merchant_ivan',   'Иван Купец'),
    (-100002, 'trader_olga',     'Ольга Торговая'),
    (-100003, 'collector_dmitry','Дмитрий Собиратель'),
    (-100004, 'dealer_marina',   'Марина Барахолка'),
    (-100005, 'antik_sergey',    'Сергей Антиквар')
) AS v(tg_id, uname, fname)
WHERE NOT EXISTS (SELECT 1 FROM users u WHERE u.telegram_id = v.tg_id);

-- Баланс для NPC
INSERT INTO balances (user_id, cr)
SELECT u.id, 500000
FROM users u WHERE u.telegram_id < -100000 AND u.telegram_id >= -100006
ON CONFLICT (user_id) DO NOTHING;

-- Профиль для NPC
INSERT INTO user_profiles (user_id, level, xp, rep)
SELECT u.id, 10, 50000, 100
FROM users u WHERE u.telegram_id < -100000 AND u.telegram_id >= -100006
ON CONFLICT (user_id) DO NOTHING;

-- Раздать каждому NPC по 8–12 случайных предметов (по 2 от каждой редкости common..rare, +1 uncommon)
-- Используем generate_series + LATERAL, чтобы каждый NPC получил реальные item_instances.
INSERT INTO item_instances (item_id, owner_id, acquired_from, price_paid)
SELECT sub.item_id, sub.owner_id, 'npc_initial', 0
FROM (
    -- Каждому NPC-пользователю раздать предметы: 3 common, 3 uncommon, 2 rare, 1 epic
    SELECT i.id as item_id, u.id as owner_id
    FROM users u
    CROSS JOIN LATERAL (
        SELECT id FROM items WHERE rarity = 'common' ORDER BY random() LIMIT 3
    ) i
    WHERE u.telegram_id BETWEEN -100005 AND -100001
    UNION ALL
    SELECT i.id, u.id
    FROM users u
    CROSS JOIN LATERAL (
        SELECT id FROM items WHERE rarity = 'uncommon' ORDER BY random() LIMIT 3
    ) i
    WHERE u.telegram_id BETWEEN -100005 AND -100001
    UNION ALL
    SELECT i.id, u.id
    FROM users u
    CROSS JOIN LATERAL (
        SELECT id FROM items WHERE rarity = 'rare' ORDER BY random() LIMIT 2
    ) i
    WHERE u.telegram_id BETWEEN -100005 AND -100001
    UNION ALL
    SELECT i.id, u.id
    FROM users u
    CROSS JOIN LATERAL (
        SELECT id FROM items WHERE rarity = 'epic' ORDER BY random() LIMIT 1
    ) i
    WHERE u.telegram_id BETWEEN -100005 AND -100001
) sub;

-- Выставить по 2–3 предмета от каждого NPC на рынок (первые невыставленные)
WITH npc_items AS (
    SELECT ii.id as instance_id, ii.owner_id, i.base_price, i.rarity,
           ROW_NUMBER() OVER (PARTITION BY ii.owner_id ORDER BY random()) as rn
    FROM item_instances ii
    JOIN items i ON ii.item_id = i.id
    JOIN users u ON ii.owner_id = u.id
    WHERE u.telegram_id BETWEEN -100005 AND -100001
      AND ii.is_listed = false
),
to_list AS (
    SELECT instance_id, owner_id, base_price, rarity FROM npc_items WHERE rn <= 3
),
inserted AS (
    INSERT INTO marketplace_listings (seller_id, item_instance_id, price, commission, status)
    SELECT
        tl.owner_id,
        tl.instance_id,
        -- Цена: base_price * (0.85..1.35) с округлением до 50
        (tl.base_price * (85 + floor(random() * 50)::int) / 100 / 50 * 50),
        0,
        'active'
    FROM to_list tl
    RETURNING id, item_instance_id
)
UPDATE item_instances SET is_listed = true, listing_id = inserted.id
FROM inserted
WHERE item_instances.id = inserted.item_instance_id;
