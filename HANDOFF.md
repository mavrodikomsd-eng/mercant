# HANDOFF — mercant

- **От:** antigravity → **Кому:** any
- **Дата:** 2026-11-26
- **Код:** `C:/Ai-Workspace/projects/mercant`
- **Ветка / удалённый репозиторий:** `main` @ `origin` (`https://github.com/mavrodikomsd-eng/mercant`, private)

## 1. Сделано в этой сессии
- Устранены все найденные экономические уязвимости: баг переводов при `to_user_id < from_user_id`, переполнение `i64` в балансах и `/admin/stats`, гоночные дюпы в скупщике/переплавке/рынке/обменах/наградах, клиентская подмена цен предприятий и экспоненциальный рост дохода, утечка `crash_at` в Краше.
- Реализованы и задеплоены: лимит 4 предприятия + продажа предприятия, выписка транзакций `/transactions`, синтез предметов `3 → 1`, живые аукционы (`/auctions`, миграция `034`), радар аномалий `>= 50 000 CR`.
- Сброшены тестовые балансы двух админ-аккаунтов (`8026042150`, `6119169993`) до `10 000 CR` и 5 перекачанных предприятий `JGstalker` до 1 ур.
- Создан приватный GitHub-репозиторий `mavrodikomsd-eng/mercant` и актуализированы проектные `.md` документы.

## 2. Ключевые затронутые файлы
- Backend: `backend/src/main.rs`, `backend/src/app/mod.rs`, `backend/src/services/{mod,admin,achievements,auctions,balances,businesses,casino,collections,items,marketplace,npcs,quests,rewards,trades}.rs`
- Миграции: `backend/migrations/033_rebalance_businesses.sql`, `backend/migrations/034_auctions.sql`
- Frontend: `frontend/src/App.tsx`, `frontend/src/lib/{api,mock}.ts`, `frontend/src/pages/{Admin,Businesses,Casino,Dashboard,Inventory,Market,NpcSell,NpcShop,Profile,Transactions}.tsx`
- Репозиторий и доки: `.gitignore`, корневые `.md`, `docs/*.md`, `infrastructure/*.md`

## 3. Результаты тестирования и проверки прода
- `cargo test --workspace --lib` (локально): **21 passed, 0 failed**.
- `npm run build` (`frontend/`): успешно (`index-BTK0wgut.js`).
- На проде `85.92.158.204`: релизная сборка `mercant-backend` прошла, миграции `033` и `034` применены, `mercant-backend`, `mercant-bot`, `caddy`, `postgresql` — все `active`, `/health` → `ok`, `/auctions` → `[]`, `https://mercant.fun/` отдаёт актуальный билд.
- `pg_dump` бэкапы идут ежедневно в `05:00` UTC (`/opt/mercant/backups/mercant_*.dump`).

## 4. Что важно учесть следующему агенту
- При сборке на сервере по SSH `cargo` не в стандартном `PATH` — вызывать с `source /root/.cargo/env && cd /opt/mercant && cargo build --release -p mercant-backend`.
- Статику фронтенда Caddy раздаёт из `/opt/mercant/frontend` (копировать содержимое `frontend/dist/*` прямо туда, не в `/opt/mercant/frontend/dist`).
- Локально в `backend/migrations/` есть лишний `026_user_stats.sql` (на проде под `026` лежит `026_feedback_kinds.sql`) — **не копировать** `026_user_stats.sql` на сервер!
- В `pupok281` (`8079260590`) оставлено предприятие `Производство "пупок"` 15-го уровня (`+518 CR/ч`, пересчитано миграцией `033`) по согласованию с балансом игрока (`12 905 CR`).

## 5. Состояние репозитория
- Ветка `main` привязана к `origin/main` (`https://github.com/mavrodikomsd-eng/mercant`), после обновления документации будет выполнен актуальный коммит и push.
