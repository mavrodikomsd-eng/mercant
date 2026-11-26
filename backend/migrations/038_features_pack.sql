-- Миграция 038: Контракты NPC, Кейсы с ключами, Лимитированные дропы, Замочек + 3 слота витрины, Кланы.

-- 1. Замочек на предметах (защита от случайной продажи/крафта/обмена)
ALTER TABLE item_instances
    ADD COLUMN IF NOT EXISTS is_locked BOOLEAN NOT NULL DEFAULT false;

-- 2. Витрина до 3 предметов в профиле (сохраняем обратную совместимость с showcase_instance_id)
ALTER TABLE user_profiles
    ADD COLUMN IF NOT EXISTS showcase_ids UUID[] NOT NULL DEFAULT '{}'::uuid[],
    ADD COLUMN IF NOT EXISTS case_keys INTEGER NOT NULL DEFAULT 0;

UPDATE user_profiles
SET showcase_ids = ARRAY[showcase_instance_id]
WHERE showcase_instance_id IS NOT NULL
  AND cardinality(showcase_ids) = 0;

-- 3. Лимитированные сезонные дропы
ALTER TABLE items
    ADD COLUMN IF NOT EXISTS available_until TIMESTAMPTZ;

INSERT INTO items (name, description, rarity, base_price, origin, available_until)
SELECT v.name, v.description, v.rarity, v.base_price, 'limited', now() + interval '14 days'
FROM (VALUES
    ('Ушанка с кокардой',       'Лимитированный зимний дроп: тёплый мех и латунная звезда.',     'uncommon',  2900),
    ('Фонарь «Сигнал-78»',      'Лимитированный зимний дроп: армейский фонарь со светофильтром.', 'rare',      5900),
    ('Термокостюм «Арктика-М»', 'Лимитированный зимний дроп: утеплённый комплект полярника.',    'epic',     11500),
    ('Сейф-тайник «Полярный»',  'Лимитированный зимний дроп: гермоконтейнер с кодовым замком.',   'legendary',24000)
) AS v(name, description, rarity, base_price)
WHERE NOT EXISTS (SELECT 1 FROM items i WHERE i.name = v.name);

-- 4. Ящики / Кейсы с ключами
CREATE TABLE IF NOT EXISTS cases (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code VARCHAR(32) NOT NULL UNIQUE,
    name VARCHAR(128) NOT NULL,
    description TEXT NOT NULL,
    price_cr BIGINT NOT NULL,
    key_cost INTEGER NOT NULL DEFAULT 1,
    min_rarity VARCHAR(24) NOT NULL DEFAULT 'common',
    sort_order INTEGER NOT NULL DEFAULT 0
);

INSERT INTO cases (code, name, description, price_cr, key_cost, min_rarity, sort_order)
SELECT v.code, v.name, v.description, v.price_cr, v.key_cost, v.min_rarity, v.sort_order
FROM (VALUES
    ('go_parcel',  'Посылка ГО',       'Снаряжение гражданской обороны: Common–Rare и шанс на Лимит.',       1800, 1, 'common',   1),
    ('bunker_safe','Сейф бункера',     'Усиленный сейф: минимум Uncommon, высокий шанс на Rare и Epic.',       4800, 2, 'uncommon', 2),
    ('imperial',   'Имперский сундук', 'Редчайшие лоты: гарантированный Rare+ и максимальный шанс Legendary.',11500, 4, 'rare',    3)
) AS v(code, name, description, price_cr, key_cost, min_rarity, sort_order)
WHERE NOT EXISTS (SELECT 1 FROM cases c WHERE c.code = v.code);

CREATE TABLE IF NOT EXISTS case_openings (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    case_code VARCHAR(32) NOT NULL,
    item_id UUID NOT NULL REFERENCES items(id),
    rarity VARCHAR(24) NOT NULL,
    used_key BOOLEAN NOT NULL DEFAULT false,
    paid_cr BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_case_openings_user ON case_openings(user_id, created_at DESC);

-- 5. Контракты (заказы от NPC)
CREATE TABLE IF NOT EXISTS npc_contracts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    npc_name VARCHAR(64) NOT NULL,
    title VARCHAR(128) NOT NULL,
    description TEXT NOT NULL,
    required_item_id UUID NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    required_qty INTEGER NOT NULL DEFAULT 1,
    reward_cr BIGINT NOT NULL,
    reward_xp BIGINT NOT NULL DEFAULT 100,
    reward_keys INTEGER NOT NULL DEFAULT 1,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_npc_contracts_exp ON npc_contracts(expires_at DESC);

CREATE TABLE IF NOT EXISTS user_contract_completions (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    contract_id UUID NOT NULL REFERENCES npc_contracts(id) ON DELETE CASCADE,
    completed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, contract_id)
);

-- 6. Кланы / Синдикаты
CREATE TABLE IF NOT EXISTS clans (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(48) NOT NULL UNIQUE,
    tag VARCHAR(8) NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    leader_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    bank_cr BIGINT NOT NULL DEFAULT 0 CHECK (bank_cr >= 0),
    level INTEGER NOT NULL DEFAULT 1,
    member_limit INTEGER NOT NULL DEFAULT 10,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS clan_members (
    clan_id UUID NOT NULL REFERENCES clans(id) ON DELETE CASCADE,
    user_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    role VARCHAR(16) NOT NULL DEFAULT 'member',
    contributed_cr BIGINT NOT NULL DEFAULT 0,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (clan_id, user_id)
);

CREATE INDEX IF NOT EXISTS idx_clans_rank ON clans(level DESC, bank_cr DESC);
