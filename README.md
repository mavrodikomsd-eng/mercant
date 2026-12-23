# MERCANT

Социальная коллекционная экономическая игра в Telegram (**Bot + Mini App**).

> **Статус:** проект закрыт и выложен как архивный open-source (аренда продакшен-сервера `mercant.fun` завершилась в декабре 2026 года). Код полностью рабочий и подходит для самостоятельного запуска или как пример связки Rust (`axum` + `sqlx` + `teloxide`) + SolidJS Telegram Mini App.

---

## Что внутри

- **Аккаунт и кошелёк:** авторизация через Telegram `initData`, валюта `CR`, опыт (`XP`), репутация (`REP`), выписка операций (`/transactions`).
- **Коллекции и инвентарь:** 16+ предметов 5 редкостей (`common` → `legendary`), векторные SVG-арты, сбор коллекций с наградами, витрина профиля, переплавка дубликатов (`2 → 1 + CR`) и синтез редкости (`3 → 1` выше).
- **Торговля и аукционы:**
  - Пользовательский рынок (комиссия `5%`, с Premium `3%`)
  - Живые аукционы с эскроу ставок, анти-снайпингом (`+2 мин`) и анонсами в канал
  - P2P-обмены предметами и `CR`
  - Прямые переводы `CR` по `@username` или `telegram_id`
  - NPC-магазин и скупщик (динамический дневной спрос `18–54%` от базовой цены)
- **Предприятия:** 4 типа (`shop`, `warehouse`, `production`, `finance`), лимит 4 на игрока, до 15 уровня (линейный баланс), пассивный доход раз в час и продажа.
- **Мини-игры и активности:** Краш, Кейс (`300 CR`), Колесо фортуны, ежедневный дроп (раз в 4 часа), стрик входов, задания, достижения, реферальная программа и групповые игры в чатах (`/drop`, `/duel`, `/steal`, `/flex`).
- **Социальное и Telegram:** публичные профили (`/players/:username`), топ игроков, уведомления в Mini App и ЛС бота, донаты/покупки за Telegram Stars (`XTR`), промокоды и розыгрыши с проверкой подписки на канал.
- **Админка и антифрод:** `/admin` (статистика, игроки, промокоды, розыгрыши, рассылки, журнал ошибок `error_logs` и радар аномалий для операций `>= 50 000 CR`).

---

## Стек

- **Backend и бот:** Rust (`axum`, `sqlx`, `tokio`, `teloxide` с патчем `Currency::XTR` в `vendor/teloxide-core`)
- **Frontend (Mini App):** TypeScript, SolidJS, Vite
- **БД:** PostgreSQL (миграции `sqlx::migrate!` + резервные копии `pg_dump`)
- **Деплой:** Linux VPS + `systemd` + `caddy` (HTTPS)

---

## Локальный запуск

1. Поднять PostgreSQL и скопировать `.env.example` в `.env`, заполнив переменные (`DATABASE_URL`, `TELEGRAM_BOT_TOKEN`, `APP_BASE_URL`, при необходимости `ADMIN_TELEGRAM_IDS`).
2. Прогнать тесты бэкенда:
   ```bash
   cd backend
   cargo test --workspace --lib
   ```
3. Запустить фронтенд (для просмотра UI без БД можно указать `VITE_MOCK=1` в `frontend/.env.local`):
   ```bash
   cd frontend
   npm install
   npm run build
   ```

---

## Структура и документация

- `backend/` — HTTP API (`axum`), воркеры и SQL-миграции (`sqlx`)
- `bot/` — Telegram-бот (`teloxide`)
- `frontend/` — Mini App на SolidJS
- `vendor/teloxide-core/` — патч для поддержки Telegram Stars (`XTR`)
- `infrastructure/` — примеры `docker-compose.yml` и инструкции выкладки
- [ARCHITECTURE.md](ARCHITECTURE.md) — карта кодовой базы и потоков данных
- [docs/](docs/) — спецификации (`API.md`, `ECONOMY.md`, `DATABASE.md`, `SECURITY.md`, `ROADMAP.md`)
- [CHANGELOG.md](CHANGELOG.md), [DECISIONS.md](DECISIONS.md), [KNOWN_ISSUES.md](KNOWN_ISSUES.md) — история проекта и технические заметки

---

## Заметки перед запуском в прод

- В `backend/migrations/` локально лежит лишний файл `026_user_stats.sql` (на проде применялась `026_feedback_kinds.sql`). При первом запуске с нуля проверьте порядок миграций.
- На проде фронтенд раздавался через Caddy из `/opt/mercant/frontend`.

---

## Лицензия и репозиторий

- Репозиторий: [github.com/mavrodikomsd-eng/mercant](https://github.com/mavrodikomsd-eng/mercant)
- Лицензия: [MIT с обязательным указанием авторства](LICENSE) — можно свободно использовать, изменять и запускать у себя при соблюдении условия ниже.
- **Указание автора (обязательное условие лицензии):** любой публичный хостинг, форк или производный проект на базе этого кода обязан явно указать автора (`mavrodikomsd-eng`) и ссылку на оригинал ([github.com/mavrodikomsd-eng/mercant](https://github.com/mavrodikomsd-eng/mercant)) в заметном месте (описание бота, интерфейс Mini App или README форка).
