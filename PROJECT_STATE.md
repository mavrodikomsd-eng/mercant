# PROJECT_STATE — mercant

> Единый источник правды о проекте. Формат: факты, не гипотезы.
> Непроверенное помечается `[unverified]`.

- **Проект:** mercant
- **Код:** `C:/Ai-Workspace/projects/mercant`
- **Репозиторий:** `https://github.com/mavrodikomsd-eng/mercant` (private, ветка `main`)
- **Продакшен:** `https://mercant.fun` (VPS `85.92.158.204`, бот `@mercanteebot`, канал `@mercante_channel`)
- **Статус:** closed | Проект закрыт 2026-12-23 (аренда VPS закончилась, за месяц не было притока пользователей). Код сохранён локально и в приватном GitHub.
- **Последнее обновление:** 2026-12-23 (antigravity)

## Текущее состояние (проверено 2026-11-26)

- **Backend (`mercant-backend`):** Rust + Axum, бинарник `/opt/mercant/target/release/mercant-backend`, сервис `systemd` `active`, `/health` → `ok`, `/auctions` → `[]`.
- **Telegram Bot (`mercant-bot`):** Rust + `teloxide` (с патчем `vendor/teloxide-core` для `XTR`), сервис `systemd` `active`. Команды: `/start`, `/balance`, `/profile`, `/streak`, `/inventory`, `/market`, `/top`, `/topup`, `/premium`, `/promo`, `/feedback`, `/help`.
- **Frontend (Mini App):** TypeScript + SolidJS (`frontend/dist` → `/opt/mercant/frontend`), отдаётся через Caddy (`index-BTK0wgut.js`), 16+ экранов включая `/admin`, `/casino`, `/transactions`, `/trades`, `/players/:username`, `/npc-shop`, `/npc-sell`, `/businesses`, `/market` (объявления + аукционы).
- **База данных:** PostgreSQL на VPS, применены все 34 миграции (`001`..`034_auctions.sql`). Ежедневный `pg_dump` бэкап настроен в `/opt/mercant/backups/` (последний: `mercant_2026-11-26_0500.dump`).

## Проверки (актуальные)

- `cargo test --workspace --lib` (локально): **21 passed, 0 failed**.
- `npm run build` в `frontend/` (локально): успешно (`dist/assets/index-BTK0wgut.js`, 64.35 КБ gzip).
- Интеграционные тесты `backend/tests/integration_tests.rs` на Windows не запускаются без локального PostgreSQL (`[unverified]` локально), на проде БД и ключевые эндпоинты работают.
- Продакшен-сервисы на `85.92.158.204`: `mercant-backend`, `mercant-bot`, `caddy`, `postgresql` — все `active`.

## Реализованные ключевые системы (с 2026-11-19 по 2026-11-26)

- **Админка, промокоды и розыгрыши:** `/admin` (доступ по `ADMIN_TELEGRAM_IDS`), промокоды CR и `%` скидка Stars, розыгрыши с авто-финишем и автопостом в `@mercante_channel`, проверка подписки через `getChatMember`, массовые рассылки и диагностика `error_logs`.
- **Социалка и пуши:** профили игроков, витрина, предложения обменов, личные пуш-уведомления в Telegram с кнопкой Mini App.
- **Экономический аудит и исправления (2026-11-26):**
  - Исправлен баг `transfer_cr` с подменой баланса получателя при порядке UUID + добавлены `checked_add`/`checked_sub`.
  - Закрыты гонки (`FOR UPDATE` + `credit_in_tx`/`debit_in_tx` в единой транзакции) в скупщике, переплавке, рынке, обменах, дропе, стрике, коллекциях, достижениях и квестах.
  - Скупщик перебалансирован (18–54% от базы, максимум 60%) — покупка у NPC и продажа скупщику всегда убыточна.
  - Предприятия переведены на серверные цены/эффекты, линейный рост, потолок 15 ур. (миграция `033`) и лимит **4 предприятия** + продажа/снос.
  - Казино Краш: скрыт `crash_at` до завершения раунда (`/casino/crash/:id/status`), `HOUSE_EDGE = 10%`, мин. кэшаут `1.02×`.
  - Добавлены: выписка `/transactions`, синтез предметов `3 → 1`, живые аукционы (`/auctions`, миграция `034`), радар аномалий `>= 50 000 CR`.

## Важные технические заметки

- Локально в `backend/migrations/` присутствует лишний файл `026_user_stats.sql` (на проде для версии `026` применена `026_feedback_kinds.sql`) — при деплое новых миграций не копировать `026_user_stats.sql` на сервер.
- Фронтенд Caddy отдаёт из `/opt/mercant/frontend` (не `/opt/mercant/frontend/dist`).
