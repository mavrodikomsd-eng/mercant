# ARCHITECTURE — mercant

> Карта кодовой базы: модули, границы, потоки данных, точки входа.
> Обновлено: 2026-11-26.

## Назначение
MERCANT — экономическая коллекционная онлайн-игра для Telegram (Bot + Mini App). Модульный монолит, в котором вся игровая логика, расчёт цен, RNG и транзакционная безопасность сосредоточены на сервере (`backend`).

## Стек
- **Backend (`backend/`):** Rust (edition 2021), Axum `0.7`, SQLx `0.8` (PostgreSQL), Tokio, Reqwest, Tower-HTTP, Tracing.
- **Telegram Bot (`bot/`):** Rust, `teloxide` + патченый `vendor/teloxide-core` (добавлен `Currency::XTR` для Telegram Stars).
- **Frontend (`frontend/`):** TypeScript, SolidJS, Vite `5.4`.
- **БД:** PostgreSQL (`sqlx::migrate!("./migrations")`), ежедневные бэкапы `pg_dump` в `/opt/mercant/backups/`.
- **Reverse proxy / TLS:** Caddy (`mercant.fun`, проксирование `/api/*` на `127.0.0.1:8080`, статика `/opt/mercant/frontend`).

## Структура репозитория
- `backend/` — HTTP API сервер, миграции БД, бизнес-сервисы (`src/services/*`), middleware логирования ошибок.
- `bot/` — Telegram-бот (`@mercanteebot`): команды, Stars-платежи, диплинки, вызовы backend по `X-Service-Key`.
- `frontend/` — Telegram Mini App (SolidJS SPA, роутинг, bottom-sheets, векторные SVG-арты, админка `/admin`).
- `vendor/teloxide-core/` — локальный патч `teloxide-core` с поддержкой `Currency::XTR`.
- `docs/` — проектная и экономическая документация (`API.md`, `ECONOMY.md`, `DATABASE.md`, `SECURITY.md`, `ROADMAP.md` и др.).
- `infrastructure/` — runbook эксплуатации (`DEPLOY.md`, `BOT_RUNBOOK.md`, `docker-compose.yml`).
- `assets/` — графические материалы (аватар бота и канала).

## Модули и границы (`backend/src/`)
- `main.rs` — инициализация конфигурации, пула БД, авто-миграций, фоновых воркеров (розыгрыши/аукционы каждые 20с, пассивный доход предприятий каждые 5 мин) и HTTP-сервера + `error_log_layer`.
- `app/mod.rs` — таблица маршрутов Axum и слой записи 4xx/5xx в `error_logs`.
- `auth/mod.rs` — валидация `X-Init-Data` (HMAC-SHA256), `user_from_header`, `admin_from_header` (строгий whitelist `ADMIN_TELEGRAM_IDS`), публичный профиль, присутствие и лидерборд.
- `services/balances.rs` — ядро валюты `CR`: транзакционные `credit_in_tx` / `debit_in_tx` (`FOR UPDATE`, `checked_add`/`checked_sub`), `transfer_cr` (блокировка пары балансов в детерминированном порядке UUID), выписка `/balances/transactions` и радар аномалий (`>= 50 000 CR`).
- `services/{items,npcs,marketplace,auctions,trades}.rs` — инвентарь, переплавка, синтез `3 → 1`, NPC-магазин и скупщик, рынок, аукционы с эскроу и анти-снайпингом, P2P-обмены.
- `services/{businesses,casino,rewards,quests,achievements,collections,referrals}.rs` — предприятия (лимит 4, макс. 15 ур.), серверно-авторитетное казино (Краш со скрытым `crash_at`, Кейс, Колесо), ежедневные дропы/стрик, прогресс и награды.
- `services/{promos,giveaways,premium,notifications,bugreports,admin,profile,userstats}.rs` — промокоды (CR и `%` скидка Stars), розыгрыши, проверка подписки `getChatMember`, Telegram DM-пуши с кнопкой Mini App, админка и обратная связь.

## Границы доверия
- **Frontend** никогда не задаёт цены, бонусы апгрейдов, множители казино или итоги наград — все суммы вычисляются только на сервере.
- **Bot** не ходит в БД напрямую — работает через HTTP API backend с заголовком `X-Service-Key`.
- **Админ-эндпоинты (`/admin/*`)** проверяют числовой `telegram_id` внутри подписанной `X-Init-Data`.

## Потоки данных
1. **Mini App → Backend:** `https://mercant.fun/api/...` → Caddy → Axum (`X-Init-Data`) → сервис → PostgreSQL (`BEGIN ... FOR UPDATE ... COMMIT`) → JSON.
2. **Оплата Stars / Bot:** Telegram Update → `mercant-bot` → `POST /balances/credit-by-telegram` или `/premium/activate-by-telegram` (`X-Service-Key`, idempotency key) → PostgreSQL.
3. **Мониторинг и события:** `error_log_layer` + `maybe_radar_in_tx` → таблица `error_logs` + ЛС админам; розыгрыши/промокоды/аукционы → Telegram Bot API в `@mercante_channel`.

## Внешние зависимости и env-переменные (без секретов)
- `BACKEND_HOST`, `BACKEND_PORT`, `DATABASE_URL`, `TELEGRAM_BOT_TOKEN`, `SERVICE_API_KEY`, `APP_BASE_URL`, `PROMO_CHANNEL_ID`, `RUST_LOG`
- Бот: `TELOXIDE_TOKEN`, `BOT_API_BASE_URL`, `SERVICE_API_KEY`, `APP_BASE_URL`
