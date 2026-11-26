# API — Документация HTTP API MERCANT

Версия: 1.0 (актуализировано по `backend/src/app/mod.rs`)  
Язык: русский  
Дата: 2026-11-26

---

## 1. Общее

- Backend на Rust + Axum (`127.0.0.1:8080`, снаружи проксируется через Caddy `https://mercant.fun/api/...`).
- **Mini App-запросы** передают заголовок `X-Init-Data` (подписанный Telegram `initData`).
- **Сервисные запросы бота** передают заголовок `X-Service-Key`.
- **Админ-эндпоинты (`/admin/*`)** дополнительно проверяют принадлежность `telegram_id` к списку `ADMIN_TELEGRAM_IDS`.
- Все суммы, цены и шансы вычисляются только на сервере. Ошибки возвращаются в JSON на русском языке.

---

## 2. Служебные и авторизация

- `GET /health` — проверка доступности (`"ok"`).
- `POST /auth/initdata` — валидация Telegram `initData`, создание/обновление пользователя, выдача профиля и баланса.
- `POST /presence` — пинг присутствия (накопление времени в игре).
- `GET /auth/leaderboard` — таблица лидеров.
- `GET /channel` — публичный `channel_id` и `channel_link` проекта.
- `GET /players?q=...` — поиск игроков по `username` / `telegram_id`.
- `GET /players/:username` — публичный профиль игрока, витрина и доступный для обмена инвентарь.

### Сервисные эндпоинты бота (`X-Service-Key`)
- `GET /auth/balance-by-telegram`
- `GET /auth/inventory-by-telegram`
- `GET /auth/profile-by-telegram`
- `POST /auth/streak-by-telegram`
- `GET /auth/collections-by-telegram`
- `POST /balances/credit`, `POST /balances/debit`, `POST /balances/credit-by-telegram`
- `POST /items/instances`
- `POST /rewards/referral`
- `POST /premium/activate-by-telegram`
- `POST /promos/redeem-by-telegram`, `GET /promos/active-discount-by-telegram`, `POST /promos/consume-discount`
- `POST /giveaways/join-by-telegram`

---

## 3. Балансы, переводы и выписка

- `GET /balances/:user_id` — текущий баланс `CR`.
- `GET /balances/transactions?limit=40` — личная история операций по `X-Init-Data` (до 100 записей).
- `POST /balances/transfer` — перевод `CR` по `UUID`, `@username` или `telegram_id` (блокировка пары балансов по порядку UUID, `checked_sub`/`checked_add`, радар при `>= 50 000 CR`).

---

## 4. Предметы, инвентарь и синтез

- `GET /items` — каталог предметов.
- `GET /items/:id` — предмет по ID.
- `GET /inventory/:user_id` — экземпляры предметов игрока.
- `POST /inventory/smelt` — переплавка 2 одинаковых предметов в 1 + бонус `CR` (`150..2500 CR`, `FOR UPDATE`).
- `POST /inventory/craft` — синтез 3 свободных предметов одной редкости + доплата `CR` в случайный предмет следующей редкости (`150 / 400 / 1000 / 2500 CR`).

---

## 5. NPC-магазин и скупщик

- `GET /npc/shop` — ассортимент NPC-магазина и сегодняшние курсы скупки (`18–54%` от базы, максимум `60%`).
- `POST /npc/buy` — покупка предмета у NPC в единой транзакции.
- `POST /npc/sell` — продажа экземпляра скупщику (`FOR UPDATE`, проверка активных обменов, `DELETE ... RETURNING id`).

---

## 6. Рынок, аукционы и обмены

- `GET /marketplace` — активные объявления рынка.
- `POST /marketplace/listings` — выставить предмет (`5%` комиссия, `3%` с Premium).
- `POST /marketplace/listings/:id/buy` — купить лот (запрет покупки своего лота).
- `POST /marketplace/listings/:id/cancel` — снять свой лот.
- `GET /auctions` — активные и недавние завершённые аукционы.
- `POST /auctions` — выставить предмет на аукцион (`start_price >= 100`, `min_step >= 10`, `1–48 ч`, опция анонса в канал).
- `POST /auctions/:id/bid` — ставка с заморозкой CR и возвратом перебитой ставки прошлому лидеру + анти-снайпинг `+2 мин`.
- `POST /auctions/:id/cancel` — отмена аукциона продавцом (только если нет ставок).
- `GET /trades`, `POST /trades`, `POST /trades/:id/accept`, `POST /trades/:id/reject`, `POST /trades/:id/cancel` — P2P-обмены предметами и CR.

---

## 7. Предприятия

- `GET /businesses/:user_id` — список предприятий игрока.
- `GET /businesses/:business_id/:user_id` — детали предприятия.
- `POST /businesses` — покупка предприятия (лимит **4 на игрока**, цены и статы только серверные: `shop`, `warehouse`, `production`, `finance`).
- `POST /businesses/:business_id/upgrade` — улучшение (макс. **15 ур.**, линейная формула, стоимость и бонусы только серверные).
- `POST /businesses/:business_id/claim-income` — вывод накопленного дохода (`POST /businesses/:business_id/:user_id/claim-income`).
- `POST /businesses/:business_id/sell` — продажа/снос предприятия (`50%` базы + `35%` вложений в апгрейды + накопленный доход).

---

## 8. Казино (серверно-авторитетное)

- `POST /casino/crash/start` — старт раунда Краш (`10..5000 CR`, `HOUSE_EDGE = 10%`; `crash_at` клиенту **не** возвращается).
- `GET /casino/crash/:id/status` — проверка полёта без раскрытия `crash_at` до момента взрыва.
- `POST /casino/crash/:id/cashout` — кэшаут по серверному времени (`>= 1.02×`).
- `POST /casino/case/open` — открытие кейса (`300 CR`).
- `POST /casino/wheel/spin` — колесо фортуны (`10..5000 CR`, антиспам 2с).

---

## 9. Прогресс, промокоды, розыгрыши, уведомления и профиль

- `GET /collections`, `GET /collections/:id/items`, `POST /collections/:id/claim`
- `GET /quests`, `GET /quests/:id`, `POST /quests/:id/claim`
- `GET /achievements`, `GET /achievements/:id`, `POST /achievements/:id/claim`
- `GET|POST /rewards/daily`, `GET|POST /rewards/streak`, `GET /rewards/referral`
- `GET|POST /profile/showcase`, `GET /premium/status`
- `POST /promos/redeem`, `GET /promos/my-discount`
- `GET /giveaways`, `POST /giveaways/:id/join`
- `POST /feedback/bug` — баг-репорты и предложения
- `POST /errors/client` — репорт клиентских ошибок в `error_logs`
- `GET /notifications/:user_id`, `POST /notifications/:id/:user_id/read`, `GET|POST /settings/notifications`

---

## 10. Админ-панель (`/admin/*`, только `ADMIN_TELEGRAM_IDS`)

- `GET /admin/stats` — статистика (защищена от переполнения `BIGINT`)
- `POST /admin/settings/channel` — привязка Telegram-канала
- `GET /admin/users`, `POST /admin/users/:id/balance`, `POST /admin/users/:id/give-item`, `POST /admin/users/:id/ban`
- `GET|POST /admin/promos`, `POST /admin/promos/:id/toggle`, `POST /admin/promos/:id/publish`
- `GET|POST /admin/giveaways`, `POST /admin/giveaways/:id/{finish,cancel,publish}`
- `GET /admin/bug-reports`, `POST /admin/feedback/{reward,reject}`
- `POST /admin/broadcast` — рассылка игрокам от имени бота
- `GET /admin/logs`, `POST /admin/logs/clear` — просмотр `error_logs` (включая `source='radar'`)
- `POST /admin/businesses/calculate-income` — ручной расчёт дохода предприятий (`admin` или `X-Service-Key`)
