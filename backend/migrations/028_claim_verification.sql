-- Миграция 028: проверки клейма заданий и достижений по счётчикам действий.
-- До сих пор награду можно было забрать без выполнения условия — теперь клейм
-- сверяется с user_stats (счётчики инкрементируются обработчиками действий).

-- Задания: ключ счётчика, по которому считается прогресс (NULL = условие не проверяется)
ALTER TABLE quests ADD COLUMN IF NOT EXISTS stat_key VARCHAR(64);
UPDATE quests SET stat_key = 'marketplace_purchases' WHERE title = 'Три покупки' AND stat_key IS NULL;
UPDATE quests SET stat_key = 'npc_sales' WHERE title = 'Первый навар' AND stat_key IS NULL;
UPDATE quests SET stat_key = 'items_acquired' WHERE title = 'Пополнение полки' AND stat_key IS NULL;
UPDATE quests SET stat_key = 'trades_accepted' WHERE title = 'Честный обмен' AND stat_key IS NULL;

COMMENT ON COLUMN quests.stat_key IS 'Ключ счётчика user_stats для проверки выполнения (NULL = без проверки)';

-- Отметки получения заданий — повторный клейм закрыт
CREATE TABLE IF NOT EXISTS user_quests (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    quest_id UUID NOT NULL REFERENCES quests(id) ON DELETE CASCADE,
    claimed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, quest_id)
);

COMMENT ON TABLE user_quests IS 'Полученные награды за задания (защита от повторного клейма)';

-- Достижения: какой счётчик питает каждое достижение (шаг ступени = step × номер ступени)
UPDATE achievements SET tier_requirements = tier_requirements || '{"key": "marketplace_purchases"}'::jsonb WHERE title = 'Первая сделка';
UPDATE achievements SET tier_requirements = tier_requirements || '{"key": "collections_completed"}'::jsonb WHERE title = 'Коллекционер';
UPDATE achievements SET tier_requirements = tier_requirements || '{"key": "marketplace_sales"}'::jsonb WHERE title = 'Торговец';
UPDATE achievements SET tier_requirements = tier_requirements || '{"key": "businesses_built"}'::jsonb WHERE title = 'Магнат';
UPDATE achievements SET tier_requirements = tier_requirements || '{"key": "rare_items_owned"}'::jsonb WHERE title = 'Хранитель';
