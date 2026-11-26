-- Миграция 035: расширение каталога (+26 предметов, +3 коллекции) и таблица забегов мини-игр.

INSERT INTO items (name, description, rarity, base_price, origin)
SELECT v.name, v.description, v.rarity, v.base_price, v.origin
FROM (VALUES
    -- Common (+6)
    ('Фляга «Тайга»', 'Походная алюминиевая фляга с гравировкой.', 'common', 650, 'npc_shop'),
    ('Термос «Темп»', 'Зеркальная колба, держит кипяток сутки.', 'common', 800, 'npc_shop'),
    ('Кассета МК-60', 'Чистая магнитная кассета в оригинальном футляре.', 'common', 950, 'npc_shop'),
    ('Будильник «Слава»', 'Механический настольный будильник с громким боем.', 'common', 1200, 'npc_shop'),
    ('Пластинка «Мелодия»', 'Виниловая пластинка с оркестровой записью.', 'common', 1350, 'npc_shop'),
    ('Фотоаппарат «Смена-8М»', 'Культовая шкальная камера для 35-мм плёнки.', 'common', 1500, 'npc_shop'),

    -- Uncommon (+6)
    ('Печатная книга 1961 г.', 'Юбилейное издание о первом полёте в космос.', 'uncommon', 2200, 'npc_shop'),
    ('Магнитофон «Романтик»', 'Портативный кассетник в кожзаме.', 'uncommon', 2800, 'npc_shop'),
    ('Кубок «Спартакиада»', 'Посеребрённый приз заводского турнира.', 'uncommon', 3200, 'npc_shop'),
    ('Часы «Ракета»', 'Классические механические часы, Петродворцовый завод.', 'uncommon', 3500, 'npc_shop'),
    ('Проигрыватель «Вега-109»', 'Стереопроигрыватель со встроенным фонокорректором.', 'uncommon', 3800, 'npc_shop'),
    ('Мотороллер «Вятка»', 'Металлическая модель ретро-скутера 1:12.', 'uncommon', 4100, 'npc_shop'),

    -- Rare (+5)
    ('Секстант морской', 'Навигационный прибор в деревянном ящичке.', 'rare', 4900, 'npc_shop'),
    ('Модель «Чайка ГАЗ-13»', 'Редкая литая модель правительственного седана.', 'rare', 5500, 'npc_shop'),
    ('Самовар тульский 1912 г.', 'Латунный жаровый самовар с клеймами фабрики.', 'rare', 6100, 'npc_shop'),
    ('Кинокамера «Красногорск-3»', '16-мм плёночная камера, рабочий взвод.', 'rare', 6700, 'npc_shop'),
    ('Граммофон «Дружба»', 'Труба из полированной меди, бархатный диск.', 'rare', 7200, 'npc_shop'),

    -- Epic (+5)
    ('Карта «Тунгуска»', 'Редкая карточка серии «Экспедиции», тиснение.', 'epic', 9200, 'market'),
    ('Золотой полтинник 1924 г.', 'Редкая банковская монета в слабе.', 'epic', 10400, 'market'),
    ('Олимпийский факел 1980', 'Подлинный алюминиевый факел эстафеты огня.', 'epic', 11800, 'market'),
    ('Скрипка «Мастер-1934»', 'Концертный инструмент ручной сборки в кофре.', 'epic', 12900, 'market'),
    ('Медальон «Северная звезда»', 'Сапфировая вставка в платиновой оправе.', 'epic', 13800, 'market'),

    -- Legendary (+4)
    ('Машинка «Зингер» позолоченная', 'Юбилейная швейная машинка с перламутровой росписью.', 'legendary', 16800, 'market'),
    ('Коронационный жетон 1896', 'Музейная редкость высокой пробы.', 'legendary', 19200, 'market'),
    ('Шкатулка «Фаберже»', 'Ювелирная шкатулка с гильошированной эмалью.', 'legendary', 21800, 'market'),
    ('Манускрипт «Меркант»', 'Пергаментный торговый кодекс первых купцов.', 'legendary', 24500, 'market')
) AS v(name, description, rarity, base_price, origin)
WHERE NOT EXISTS (SELECT 1 FROM items i WHERE i.name = v.name);

-- 3 новые коллекции под расширенный каталог
INSERT INTO collections (name, description, reward_cr, reward_xp, reward_special, sort_order)
SELECT v.name, v.description, v.reward_cr, v.reward_xp, v.reward_special, v.sort_order
FROM (VALUES
    ('Музыка и звук', 'Кассеты, винил, проигрыватели и граммофон.', 6500, 650, NULL, 5),
    ('Фото и навигация', 'Камеры, часы и штурманские приборы.', 7500, 750, NULL, 6),
    ('Имперский архив', 'Главные антикварные редкости MERCANT.', 15000, 1500, 'Титул «Антиквар»', 7)
) AS v(name, description, reward_cr, reward_xp, reward_special, sort_order)
WHERE NOT EXISTS (SELECT 1 FROM collections c WHERE c.name = v.name);

INSERT INTO collection_items (collection_id, item_id, is_required, sort_order)
SELECT c.id, i.id, true, s.ord
FROM (VALUES
    ('Музыка и звук', 'Пластинка «Мелодия»', 1),
    ('Музыка и звук', 'Кассета МК-60', 2),
    ('Музыка и звук', 'Магнитофон «Романтик»', 3),
    ('Музыка и звук', 'Проигрыватель «Вега-109»', 4),
    ('Музыка и звук', 'Граммофон «Дружба»', 5),
    ('Фото и навигация', 'Фотоаппарат «Смена-8М»', 1),
    ('Фото и навигация', 'Кинокамера «Красногорск-3»', 2),
    ('Фото и навигация', 'Секстант морской', 3),
    ('Фото и навигация', 'Часы «Ракета»', 4),
    ('Имперский архив', 'Самовар тульский 1912 г.', 1),
    ('Имперский архив', 'Золотой полтинник 1924 г.', 2),
    ('Имперский архив', 'Коронационный жетон 1896', 3),
    ('Имперский архив', 'Шкатулка «Фаберже»', 4),
    ('Имперский архив', 'Манускрипт «Меркант»', 5)
) AS s(col_name, item_name, ord)
JOIN collections c ON c.name = s.col_name
JOIN items i ON i.name = s.item_name
WHERE NOT EXISTS (
    SELECT 1 FROM collection_items ci WHERE ci.collection_id = c.id AND ci.item_id = i.id
);

-- Забеги аркадных мини-игр (серверная валидация времени, счёта и дневного лимита CR)
CREATE TABLE IF NOT EXISTS minigame_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    game VARCHAR(32) NOT NULL,
    score INTEGER NOT NULL DEFAULT 0,
    reward_cr BIGINT NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'playing',
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    finished_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_minigame_runs_user_game ON minigame_runs(user_id, game, finished_at DESC);
