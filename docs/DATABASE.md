# DATABASE — Модель базы данных MERCANT

Версия: 0.1
Язык: русский
Статус: предложение (не утверждено владельцем)

---

## 1. Принципы проектирования

- Игровые определения разделяются от индивидуальных экземпляров (предмет vs экземпляр предмета).
- Используются миграции для управления схемой.
- Все таблицы имеют первичные ключи, внешние ключи, индексы и правила целостности.
- Транзакции PostgreSQL используются для денежных операций.
- Таблицы сезонов (`seasons`) не создаются — сезоны отменены.
- Таблицы создаются только по мере необходимости, не ради перечисления в ТЗ.

---

## 2. Таблицы

### 2.1 users — пользователи

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор пользователя |
| telegram_id | BIGINT, UNIQUE, NOT NULL | ID пользователя в Telegram |
| username | VARCHAR(64) | Имя пользователя в Telegram (опционально) |
| first_name | VARCHAR(128) | Имя (опционально) |
| last_name | VARCHAR(128) | Фамилия (опционально) |
| language_code | VARCHAR(8) | Код языка (по умолчанию ru) |
| is_bot | BOOLEAN DEFAULT false | Является ли ботом |
| is_premium | BOOLEAN DEFAULT false | Премиум-подписка |
| premium_until | TIMESTAMP | Дата истечения премиума |
| created_at | TIMESTAMP DEFAULT now() | Дата регистрации |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |

Индексы: `telegram_id` (unique).

### 2.2 user_profiles — профили пользователей

| Поле | Тип | Описание |
|------|-----|----------|
| user_id | UUID, PK, FK → users.id | Ссылка на пользователя |
| avatar_url | VARCHAR(512) | URL аватара |
| bio | TEXT | Описание профиля |
| level | INTEGER DEFAULT 1 | Уровень игрока |
| xp | BIGINT DEFAULT 0 | Опыт |
| rep | BIGINT DEFAULT 0 | Репутация |
| total_cr_earned | BIGINT DEFAULT 0 | Всего заработано CR (статистика) |
| total_cr_spent | BIGINT DEFAULT 0 | Всего потрачено CR (статистика) |
| items_count | INTEGER DEFAULT 0 | Количество предметов в инвентаре |
| collections_completed | INTEGER DEFAULT 0 | Завершённых коллекций |
| businesses_owned | INTEGER DEFAULT 0 | Количество предприятий |
| trades_count | INTEGER DEFAULT 0 | Количество сделок |
| is_public | BOOLEAN DEFAULT true | Профиль публичный |
| show_inventory | BOOLEAN DEFAULT true | Показывать инвентарь |
| show_collections | BOOLEAN DEFAULT true | Показывать коллекции |
| show_businesses | BOOLEAN DEFAULT true | Показывать предприятия |
| show_trade_history | BOOLEAN DEFAULT true | Показывать историю сделок |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |

Индексы: `user_id` (unique, FK).

### 2.3 balances — балансы

| Поле | Тип | Описание |
|------|-----|----------|
| user_id | UUID, PK, FK → users.id | Ссылка на пользователя |
| cr | BIGINT DEFAULT 0 | Игровая валюта CR (не может быть отрицательной) |
| updated_at | TIMESTAMP DEFAULT now() | Дата последнего изменения |

Ограничение: `cr >= 0` (check constraint).

### 2.4 transactions — история операций

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор операции |
| user_id | UUID, FK → users.id | Пользователь |
| type | VARCHAR(32) | Тип операции (purchase, sale, trade, business_income, quest_reward, achievement_reward, daily_bonus, admin_bonus, transfer_in, transfer_out, commission, maintenance) |
| amount | BIGINT | Сумма операции (положительная — начисление, отрицательная — списание) |
| balance_after | BIGINT | Баланс после операции |
| reference_id | UUID | Ссылка на связанную сущность (сделка, объявление, quest и т.д.) |
| reference_type | VARCHAR(32) | Тип связанной сущности |
| description | TEXT | Описание операции (на русском) |
| created_at | TIMESTAMP DEFAULT now() | Время операции (серверное) |

Индексы: `user_id`, `created_at`, `reference_type, reference_id`.
Ограничение: проверка через транзакцию, не допускать отрицательного итогового баланса.

### 2.5 item_categories — категории предметов

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор категории |
| name | VARCHAR(128), NOT NULL | Название категории (на русском) |
| slug | VARCHAR(128), UNIQUE | Символьный код категории |
| description | TEXT | Описание категории |
| sort_order | INTEGER DEFAULT 0 | Порядок сортировки |
| is_active | BOOLEAN DEFAULT true | Категория активна |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |

Индексы: `slug` (unique), `is_active`, `sort_order`.

### 2.6 items — определения предметов (каталог)

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор предмета |
| category_id | UUID, FK → item_categories.id | Категория |
| name | VARCHAR(256), NOT NULL | Название предмета (на русском) |
| description | TEXT | Описание предмета |
| rarity | VARCHAR(32) | Редкость (common, uncommon, rare, epic, legendary и т.д.) |
| base_price | BIGINT | Базовая стоимость в CR |
| image_url | VARCHAR(512) | URL изображения предмета |
| collection_id | UUID, FK → collections.id | Коллекция или серия (опционально) |
| origin | VARCHAR(128) | Происхождение предмета |
| attributes | JSONB | Дополнительные атрибуты предмета |
| is_tradable | BOOLEAN DEFAULT true | Можно ли торговать |
| is_sellable_to_npc | BOOLEAN DEFAULT true | Можно ли продать NPC |
| is_active | BOOLEAN DEFAULT true | Предмет активен в каталоге |
| created_at | TIMESTAMP DEFAULT now() | Дата добавления в каталог |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |

Индексы: `category_id`, `rarity`, `collection_id`, `is_active`, `is_tradable`.
Редкость не равна цене — `base_price` — лишь ориентир.

### 2.7 item_instances — экземпляры предметов

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор экземпляра |
| item_id | UUID, FK → items.id | Определение предмета |
| owner_id | UUID, FK → users.id | Текущий владелец |
| condition | VARCHAR(32) | Состояние (mint, good, worn, damaged и т.д.) |
| acquired_at | TIMESTAMP DEFAULT now() | Дата получения |
| acquired_from | VARCHAR(128) | Источник получения (npc_shop, quest, trade, market, daily и т.д.) |
| price_paid | BIGINT | Цена, по которой был получен (если применимо) |
| is_listed | BOOLEAN DEFAULT false | Выставлен ли на рынок |
| listing_id | UUID, FK → marketplace_listings.id | Ссылка на объявление (если выставлен) |
| created_at | TIMESTAMP DEFAULT now() | Дата создания экземпляра |

Индексы: `owner_id`, `item_id`, `is_listed`, `listing_id`.
Один экземпляр принадлежит только одному владельцу одновременно.

### 2.8 collections — коллекции

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор коллекции |
| name | VARCHAR(256), NOT NULL | Название коллекции (на русском) |
| description | TEXT | Описание коллекции |
| image_url | VARCHAR(512) | URL изображения коллекции |
| reward_cr | BIGINT DEFAULT 0 | Награда CR за завершение |
| reward_xp | BIGINT DEFAULT 0 | Награда XP за завершение |
| reward_item_id | UUID, FK → items.id | Награда-предмет за завершение (опционально) |
| reward_special | TEXT | Описание особой награды (опционально) |
| is_permanent | BOOLEAN DEFAULT true | Коллекция постоянная (не сезонная) |
| sort_order | INTEGER DEFAULT 0 | Порядок сортировки |
| is_active | BOOLEAN DEFAULT true | Коллекция активна |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |

Индексы: `is_permanent`, `is_active`, `sort_order`.

### 2.9 collection_items — состав коллекции

| Поле | Тип | Описание |
|------|-----|----------|
| collection_id | UUID, FK → collections.id | Коллекция |
| item_id | UUID, FK → items.id | Предмет в составе коллекции |
| is_required | BOOLEAN DEFAULT true | Обязательный ли предмет для завершения |
| sort_order | INTEGER DEFAULT 0 | Порядок в коллекции |

Первичный ключ: (collection_id, item_id).
Индексы: `collection_id`, `item_id`.

### 2.10 user_collections — прогресс пользователя в коллекциях

| Поле | Тип | Описание |
|------|-----|----------|
| user_id | UUID, FK → users.id | Пользователь |
| collection_id | UUID, FK → collections.id | Коллекция |
| items_collected | INTEGER DEFAULT 0 | Количество собранных предметов |
| items_total | INTEGER DEFAULT 0 | Общее количество предметов в коллекции |
| is_completed | BOOLEAN DEFAULT false | Завершена ли коллекция |
| completed_at | TIMESTAMP | Дата завершения (опционально) |
| reward_claimed | BOOLEAN DEFAULT false | Получена ли награда за завершение |

Первичный ключ: (user_id, collection_id).
Индексы: `user_id`, `is_completed`.

### 2.11 inventory — инвентарь (представление над item_instances)

Инвентарь не является отдельной таблицей — он строится на основе `item_instances` с фильтром `owner_id`.
Для удобства запросов может быть создано материализованное представление или индекс.

### 2.12 marketplace_listings — объявления на пользовательском рынке

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор объявления |
| seller_id | UUID, FK → users.id | Продавец |
| item_instance_id | UUID, FK → item_instances.id | Экземпляр предмета |
| price | BIGINT, NOT NULL | Цена в CR |
| commission | BIGINT | Комиссия рынка (рассчитывается сервером) |
| status | VARCHAR(32) | active, sold, cancelled, expired |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |
| sold_at | TIMESTAMP | Дата продажи (если продано) |
| buyer_id | UUID, FK → users.id | Покупатель (если продано) |

Индексы: `seller_id`, `status`, `item_instance_id` (unique, когда active), `created_at`, `price`.
Ограничение: один активный экземпляр не может быть в двух объявлениях одновременно.

### 2.13 trades — обмены между игроками

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор обмена |
| initiator_id | UUID, FK → users.id | Инициатор обмена |
| partner_id | UUID, FK → users.id | Партнёр по обмену |
| status | VARCHAR(32) | pending, accepted, rejected, cancelled, completed |
| cr_from_initiator | BIGINT DEFAULT 0 | CR от инициатора |
| cr_from_partner | BIGINT DEFAULT 0 | CR от партнёра |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |
| completed_at | TIMESTAMP | Дата завершения |

Индексы: `initiator_id`, `partner_id`, `status`, `created_at`.

### 2.14 trade_items — предметы в обмене

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор записи |
| trade_id | UUID, FK → trades.id | Обмен |
| item_instance_id | UUID, FK → item_instances.id | Предмет |
| from_user_id | UUID, FK → users.id | Пользователь, который предлагает предмет |
| to_user_id | UUID, FK → users.id | Пользователь, который должен получить предмет |

Индексы: `trade_id`, `item_instance_id` (уникально в рамках активного обмена).

### 2.15 businesses — предприятия

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор предприятия |
| owner_id | UUID, FK → users.id | Владелец |
| type | VARCHAR(64) | Тип предприятия (shop, warehouse, production, transport, tech, realty, finance) |
| name | VARCHAR(256) | Название предприятия |
| level | INTEGER DEFAULT 1 | Уровень предприятия |
| income_per_interval | BIGINT DEFAULT 0 | Доход за интервал |
| expenses_per_interval | BIGINT DEFAULT 0 | Расходы за интервал |
| capacity | INTEGER DEFAULT 0 | Вместимость |
| efficiency | INTEGER DEFAULT 100 | Эффективность (процент) |
| last_calculated_at | TIMESTAMP | Время последнего расчёта дохода (серверное) |
| accumulated_income | BIGINT DEFAULT 0 | Накопленный невостребованный доход |
| max_accumulated_income | BIGINT DEFAULT 0 | Максимальный объём накопления |
| state | VARCHAR(32) | active, idle, maintenance, bankrupt |
| purchased_at | TIMESTAMP DEFAULT now() | Дата покупки/постройки |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |

Индексы: `owner_id`, `type`, `state`, `last_calculated_at`.
Ограничение: `accumulated_income <= max_accumulated_income`.

### 2.16 business_upgrades — улучшения предприятий

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор улучшения |
| business_id | UUID, FK → businesses.id | Предприятие |
| type | VARCHAR(64) | Тип улучшения |
| cost | BIGINT | Стоимость в CR |
| effect | JSONB | Эффект улучшения (доход, эффективность, вместимость) |
| purchased_at | TIMESTAMP DEFAULT now() | Дата покупки |

Индексы: `business_id`.

### 2.17 quests — задания

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор задания |
| title | VARCHAR(256), NOT NULL | Название задания (на русском) |
| description | TEXT | Описание задания |
| type | VARCHAR(64) | Тип задания (collection, trade, business, market, etc.) |
| target_value | BIGINT | Целевое значение |
| reward_cr | BIGINT DEFAULT 0 | Награда CR |
| reward_xp | BIGINT DEFAULT 0 | Награда XP |
| reward_item_id | UUID, FK → items.id | Награда-предмет (опционально) |
| starts_at | TIMESTAMP | Дата начала |
| ends_at | TIMESTAMP | Дата окончания (месячные задания) |
| is_active | BOOLEAN DEFAULT true | Задание активно |
| sort_order | INTEGER DEFAULT 0 | Порядок сортировки |

Индексы: `is_active`, `starts_at`, `ends_at`, `type`.

### 2.18 achievements — определения достижений

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор достижения |
| title | VARCHAR(256), NOT NULL | Название достижения (на русском) |
| description | TEXT | Описание достижения |
| category | VARCHAR(64) | Категория (capital, collections, businesses, trades, other) |
| max_tier | INTEGER DEFAULT 4 | Максимальная ступень (4: бронза, серебро, золото, платина) |
| tier_requirements | JSONB | Требования для каждой ступени |
| reward_cr | BIGINT DEFAULT 0 | Базовая награда CR |
| reward_xp | BIGINT DEFAULT 0 | Базовая награда XP |
| is_hidden | BOOLEAN DEFAULT false | Скрытое достижение (прогресс не показывается) |
| is_active | BOOLEAN DEFAULT true | Достижение активно |

Индексы: `category`, `is_hidden`, `is_active`.

### 2.19 user_achievements — получение достижений пользователем

| Поле | Тип | Описание |
|------|-----|----------|
| user_id | UUID, FK → users.id | Пользователь |
| achievement_id | UUID, FK → achievements.id | Достижение |
| current_tier | INTEGER DEFAULT 0 | Текущая ступень (0 = не получено) |
| progress | BIGINT DEFAULT 0 | Текущий прогресс |
| claimed_at | TIMESTAMP | Дата получения награды |

Первичный ключ: (user_id, achievement_id).
Индексы: `user_id`, `current_tier`.

### 2.20 events — события

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор события |
| title | VARCHAR(256), NOT NULL | Название события (на русском) |
| description | TEXT | Описание события |
| type | VARCHAR(64) | Тип (holiday, admin) |
| starts_at | TIMESTAMP | Дата начала |
| ends_at | TIMESTAMP | Дата окончания |
| is_active | BOOLEAN DEFAULT true | Событие активно |
| created_by | UUID, FK → users.id | Администратор, создавший событие |

Индексы: `is_active`, `starts_at`, `ends_at`, `type`.

### 2.21 notifications — уведомления

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор уведомления |
| user_id | UUID, FK → users.id | Пользователь |
| type | VARCHAR(64) | Тип (trade, exchange, purchase, system, event, feedback) |
| title | VARCHAR(256) | Заголовок уведомления (на русском) |
| message | TEXT | Текст уведомления |
| data | JSONB | Дополнительные данные (ссылки, ID) |
| is_read | BOOLEAN DEFAULT false | Прочитано ли |
| sent_via_bot | BOOLEAN DEFAULT false | Отправлено ли через бота |
| created_at | TIMESTAMP DEFAULT now() | Время создания |

Индексы: `user_id`, `is_read`, `created_at`, `type`.

### 2.22 user_settings — настройки пользователя

| Поле | Тип | Описание |
|------|-----|----------|
| user_id | UUID, PK, FK → users.id | Пользователь |
| notifications_trades | BOOLEAN DEFAULT true | Уведомления о сделках |
| notifications_exchanges | BOOLEAN DEFAULT true | Уведомления об обменах |
| notifications_purchases | BOOLEAN DEFAULT true | Уведомления о покупках |
| notifications_system | BOOLEAN DEFAULT true | Системные уведомления |
| notifications_events | BOOLEAN DEFAULT true | Уведомления о событиях |
| notifications_feedback | BOOLEAN DEFAULT true | Уведомления об обратной связи |
| theme | VARCHAR(16) DEFAULT 'dark' | Тема интерфейса (dark, light) |
| language | VARCHAR(8) DEFAULT 'ru' | Язык интерфейса |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |

Индексы: `user_id` (unique, FK).

### 2.23 feedback_tickets — обращения обратной связи

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор обращения |
| user_id | UUID, FK → users.id | Пользователь |
| category | VARCHAR(64) | Категория (suggestion, feature, advice, complaint, bug) |
| title | VARCHAR(256) | Заголовок обращения |
| description | TEXT | Описание обращения |
| screenshot_url | VARCHAR(512) | URL скриншота (опционально) |
| status | VARCHAR(32) | new, reviewing, accepted, planned, rejected, done |
| ticket_number | VARCHAR(32), UNIQUE | Уникальный номер обращения |
| admin_response | TEXT | Ответ администратора |
| responded_at | TIMESTAMP | Дата ответа |
| responded_by | UUID, FK → users.id | Администратор, ответивший |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |
| updated_at | TIMESTAMP DEFAULT now() | Дата обновления |

Индексы: `user_id`, `status`, `category`, `ticket_number` (unique), `created_at`.

### 2.24 feedback_messages — сообщения в обращении

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор сообщения |
| ticket_id | UUID, FK → feedback_tickets.id | Обращение |
| user_id | UUID, FK → users.id | Автор сообщения |
| message | TEXT | Текст сообщения |
| created_at | TIMESTAMP DEFAULT now() | Дата создания |

Индексы: `ticket_id`, `created_at`.

### 2.25 contributors — участники Contributors

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор участника |
| name | VARCHAR(256) | Имя или псевдоним |
| category_ideas | BOOLEAN DEFAULT false | Категория Ideas |
| category_bug_hunters | BOOLEAN DEFAULT false | Категория Bug Hunters |
| category_design | BOOLEAN DEFAULT false | Категория Design |
| category_community | BOOLEAN DEFAULT false | Категория Community |
| category_developers | BOOLEAN DEFAULT false | Категория Developers |
| consent_public | BOOLEAN DEFAULT false | Согласие на публичное размещение имени |
| created_at | TIMESTAMP DEFAULT now() | Дата добавления |

Индексы: каждая категория (для фильтрации).

### 2.26 contributor_contributions — вклад участников

| Поле | Тип | Описание |
|------|-----|----------|
| id | UUID, PK | Уникальный идентификатор вклада |
| contributor_id | UUID, FK → contributors.id | Участник |
| type | VARCHAR(64) | Тип вклада (idea, bug, design, code, community) |
| description | TEXT | Описание вклада |
| implemented | BOOLEAN DEFAULT false | Реализовано ли |
| reference_url | VARCHAR(512) | Ссылка на реализацию или обсуждение |
| created_at | TIMESTAMP DEFAULT now() | Дата добавления |

Индексы: `contributor_id`, `implemented`.

---

## 3. Связи и ограничения

- `users` 1:N `user_profiles`, `balances`, `transactions`, `item_instances` (владелец), `marketplace_listings` (продавец), `trades` (инициатор/партнёр), `businesses` (владелец), `user_collections`, `user_achievements`, `notifications`, `feedback_tickets`
- `item_categories` 1:N `items`
- `items` 1:N `item_instances`, `collection_items`
- `collections` 1:N `collection_items`, `user_collections`
- `item_instances` 1:N `marketplace_listings` (через listing_id), `trade_items`
- `marketplace_listings` 1:1 `item_instances` (активное объявление)
- `trades` 1:N `trade_items`
- `businesses` 1:N `business_upgrades`
- `quests` — нет direct FK к пользователю (прогресс может храниться отдельно, если потребуется)
- `achievements` 1:N `user_achievements`
- `feedback_tickets` 1:N `feedback_messages`
- `contributors` 1:N `contributor_contributions`

### Ограничения целостности

- `balances.cr >= 0` — не допускать отрицательного баланса
- Один активный экземпляр предмета не может быть в двух объявлениях рынка одновременно
- Один экземпляр предмета принадлежит только одному владельцу
- `user_collections.items_collected <= user_collections.items_total`
- `businesses.accumulated_income <= businesses.max_accumulated_income`
- Все денежные изменения происходят в транзакциях PostgreSQL

### Индексы для производительности

- Поиск по пользователю: `user_id` почти во всех таблицах
- Поиск по статусу: `status` в `marketplace_listings`, `trades`, `feedback_tickets`
- Поиску по времени: `created_at` в `transactions`, `notifications`, `feedback_tickets`
- Поиску предметов: `owner_id`, `item_id` в `item_instances`

---

## 4. Миграции и дополнительные таблицы продакшена (018–034)

Актуальная схема управляется автоматически через `sqlx::migrate!("./migrations")` в `backend/migrations/` (34 файла до `034_auctions.sql`; локальный `026_user_stats.sql` — дублирующий файл, не используемый на проде).

Помимо базовых таблиц (раздел 2), в продакшене работают:
- `casino_rounds` (`018`) — раунды Краша, Кейса и Колеса фортуны (`bet`, `crash_at`, `multiplier`, `payout`, `status`).
- `bug_reports` (`024`, `026_feedback_kinds`) — обращения, баг-репорты и идеи игроков (с наградами CR).
- `user_stats` (`026`/`028`) — агрегированные счётчики действий для проверки заданий и достижений.
- `user_profiles` расширения (`022`, `025`, `027`, `029`, `030`) — `last_daily_at`, `referrer_id`, `ref_earned_cr`, `last_seen_at`, `hours_in_game`, `streak_days`, `last_streak_at`, `showcase_instance_id`, `premium_until`.
- `promo_codes`, `promo_redemptions`, `app_settings` (`031`) — промокоды (CR / скидка Stars), активации и настройки канала (`promo_channel`, `promo_channel_link`).
- `giveaways`, `giveaway_entries` (`031`) — розыгрыши призов и участники.
- `error_logs` (`032`) — централизованный журнал ошибок (`backend`, `frontend`, `bot`) и срабатываний радара (`source = 'radar'`).
- `auctions`, `auction_bids` (`034`) — живые аукционы с эскроу ставок и анти-снайпингом.

