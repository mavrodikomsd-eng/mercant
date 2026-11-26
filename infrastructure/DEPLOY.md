# DEPLOY — выкладка MERCANT на VPS (F3 Cloud, Ubuntu 24.04)

> Рабочий процесс: агент не может сам подключаться к серверу из своей среды —
> агент даёт команды блоками, владелец вставляет их в SSH-терминал и присылает вывод.
> Домен: **mercant.fun** (reg.ru, куплен 2026-11-19). Сервер: DE-RZ9-2 (2 vCPU / 4 ГБ / 60 ГБ).

## 0. Что нужно до старта

- IP сервера и root-пароль из панели F3 Cloud
- Токен бота MERCANT (у владельца в @BotFather)
- Доступ к панели reg.ru → «Мои домены» → mercant.fun → DNS

## 1. DNS (reg.ru)

Панель домена → DNS-записи → добавить:
```
A     @     <IP сервера>     TTL 3600
A     www   <IP сервера>     TTL 3600   (опционально)
```
Проверка распространения: `ping mercant.fun` должен отвечать IP сервера (до часа времени).

## 2. Первый вход и базовая защита (root@IP)

```bash
apt update && apt upgrade -y
passwd                      # сменить root-пароль на свой
apt install -y ufw fail2ban
ufw allow OpenSSH && ufw allow 80 && ufw allow 443 && ufw --force enable
```

## 3. PostgreSQL

```bash
apt install -y postgresql
sudo -u postgres psql <<'SQL'
CREATE USER mercant WITH PASSWORD 'СЮДА_ПАРОЛЬ_БД';
CREATE DATABASE mercant OWNER mercant;
SQL
```
Пароль БД записать — он идёт в .env. Душить БД не нужно: 4 ГБ RAM хватает дефолтных настроек.

## 4. Rust и сборка бэкенда

```bash
apt install -y build-essential pkg-config git curl
curl https://sh.rustup.rs -sSf | sh -s -- -y
source $HOME/.cargo/env
mkdir -p /opt/mercant && cd /opt/mercant
# код заливаем из git (после первого коммита) или scp:
#   scp -r C:\Ai-Workspace\projects\mercant\backend root@IP:/opt/mercant/
cd /opt/mercant/backend
cargo build --release        # ~5–10 минут на 2 vCPU
```
Миграции применяются сами при старте (`sqlx::migrate!`, каталог `backend/migrations`, 17 шт).

## 5. Конфиг бэкенда

`/opt/mercant/backend/.env`:
```
BACKEND_HOST=127.0.0.1
BACKEND_PORT=8080
RUST_LOG=info
APP_BASE_URL=https://mercant.fun
DATABASE_URL=postgresql://mercant:ПАРОЛЬ_БД@localhost:5432/mercant
TELEGRAM_BOT_TOKEN=<токен из @BotFather>
```

`/etc/systemd/system/mercant-backend.service`:
```ini
[Unit]
Description=MERCANT backend
After=network.target postgresql.service

[Service]
WorkingDirectory=/opt/mercant/backend
EnvironmentFile=/opt/mercant/backend/.env
ExecStart=/opt/mercant/backend/target/release/mercant-backend
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
```
Имя бинарника сверить: `ls target/release/`.
```bash
systemctl daemon-reload && systemctl enable --now mercant-backend
systemctl status mercant-backend --no-pager   # должно быть active (running)
curl -s http://127.0.0.1:8080/health
```

## 6. Фронтенд

Собирается на Windows-машине (быстрее, чем на сервере):
```
cd C:\Ai-Workspace\projects\mercant\frontend
set VITE_API_BASE_URL=https://mercant.fun/api && npm run build
```
Залить: `scp -r dist root@IP:/opt/mercant/frontend`
(тот же origin → проблем с CORS нет; `/api/*` проксируется на бэкенд).

## 7. Caddy — HTTPS и прокси

```bash
apt install -y debian-keyring debian-archive-keyring apt-transport-https curl
curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' > /etc/apt/sources.list.d/caddy-stable.list
apt update && apt install -y caddy
```

`/etc/caddy/Caddyfile`:
```
mercant.fun {
    handle_path /api/* {
        reverse_proxy 127.0.0.1:8080
    }
    root * /opt/mercant/frontend
    try_files {path} /index.html
    file_server
}
```
```bash
systemctl reload caddy
```
Сертификат Let's Encrypt Caddy получит сам — но только когда DNS уже смотрит на сервер.
Проверка: `https://mercant.fun/health` → OK (через прокси `/api/health`: `https://mercant.fun/api/health`).

## 8. Бот

```bash
cd /opt/mercant/bot && cargo build --release
```
`/opt/mercant/bot/.env`:
```
TELOXIDE_TOKEN=<токен из @BotFather>
BOT_API_BASE_URL=http://127.0.0.1:8080
```
`/etc/systemd/system/mercant-bot.service` — аналогично бэкенду (After=mercant-backend).

Бот работает через long polling — домен ему не нужен.

## 9. Привязка Mini App в Telegram

@BotFather → `/mybots` → бот MERCANT → **Bot Settings → Menu Button** → «Configure menu button» →
URL: `https://mercant.fun`, текст: «Открыть MERCANT».
Проверка: открыть бота в Telegram → кнопка слева от поля ввода → Mini App открывается и авторизуется через initData.

## 10. Бэкапы

```bash
mkdir -p /opt/mercant/backups
crontab -e
# добавить (каждый день в 04:00, хранить 7):
# 0 4 * * * pg_dump -U mercant mercant | gzip > /opt/mercant/backups/mercant-$(date +\%a).sql.gz
```
Раз в неделю скачивать бэкап себе: `scp root@IP:/opt/mercant/backups/mercant-Mon.sql.gz C:\1\backups\`

## 11. Обновления игры

```bash
cd /opt/mercant/backend && git pull && cargo build --release && systemctl restart mercant-backend
# фронт: собрать локально, scp dist, Caddy перечитывать не нужно
```

## 12. Чеклист «всё живое»

- [ ] `ping mercant.fun` → IP сервера
- [ ] `https://mercant.fun` → открывается Mini App с замком HTTPS
- [ ] `https://mercant.fun/api/health` → ответ бэкенда
- [ ] Вход через Telegram в Mini App создаёт пользователя
- [ ] Покупка в NPC-магазине меняет баланс в БД
- [ ] Бот отвечает на /start и /balance
- [ ] Кнопка Menu Button открывает Mini App в Telegram
- [ ] Бэкап-файл появился в /opt/mercant/backups

## Известные ловушки

- **Порядок**: DNS сначала, Caddy после — иначе сертификат не выдастся.
- **Секреты**: .env-файлы лежат только на сервере, в git не попадают.
- **Демо-режим**: на проде `VITE_MOCK` НЕ устанавливать — фронт должен смотреть на реальный API.
- **PostgreSQL на этой машине не установлен** (Windows, нет прав админа) — все DB-проверки [unverified] до первого запуска на VPS.
