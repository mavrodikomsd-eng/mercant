# MERCANT — как запустить и работать с ботом/сервером

## Что где живёт (сервер 85.92.158.204, логин root)

| Что | Где |
|---|---|
| Исходники | /opt/mercant/{backend,bot,frontend} |
| Статика Mini App (Caddy root) | /opt/mercant/frontend (копировать `frontend/dist/*` прямо сюда) |
| Бинарники после сборки | /opt/mercant/target/release/{mercant-backend,mercant-bot} |
| Конфиги | /opt/mercant/bot/.env (TELOXIDE_TOKEN, SERVICE_API_KEY, BOT_API_BASE_URL) и /opt/mercant/backend/.env (DATABASE_URL, TELEGRAM_BOT_TOKEN, SERVICE_API_KEY) |
| Сервисы systemd | mercant-bot.service, mercant-backend.service, caddy |
| База данных | PostgreSQL, имя базы mercant |
| Бэкапы БД | /opt/mercant/backups/ (крон каждый день 05:00 UTC, хранить 7) |

## Запуск / перезапуск (обычно этого достаточно)

```bash
ssh root@85.92.158.204          # пароль или ключ mercant_deploy
systemctl restart mercant-backend mercant-bot
systemctl is-active mercant-backend mercant-bot   # должно быть active active
journalctl -u mercant-bot -n 20 --no-pager        # последние строки лога бота
```

Сервисы настроены с Restart=always: после перезагрузки сервера поднимаются сами. Если после перезагрузки НЕ работают — `systemctl status mercant-bot` покажет причину.

## Если бот «не отвечает»

1. `systemctl is-active mercant-bot` → inactive/failed?
   - запусти: `systemctl start mercant-bot`
   - снова падает → смотри лог: `journalctl -u mercant-bot -n 30 --no-pager`
2. Частые причины:
   - **TOKEN битый** → teloxide паникует «Failed to retrieve 'me'». Проверка: `curl https://api.telegram.org/bot$(grep ^TELOXIDE_TOKEN= /opt/mercant/bot/.env | cut -d= -f2-)/getMe` → должно быть ok:true
   - **Порт 8080 не слушается** → бэкенд упал: `systemctl restart mercant-backend && curl http://127.0.0.1:8080/health` → ok
   - **Нет сети/телеграм недоступен с сервера** → `ping api.telegram.org`
3. Бот отвечает «Cannot parse an update» — это не фатально (старый баг библиотеки, уже пропатчен вендор-патчем vendor/teloxide-core).

## Пересборка после изменения кода

```bash
export PATH=$HOME/.cargo/bin:$PATH   # cargo не в PATH по умолчанию
cd /opt/mercant && cargo build --release   # собирает ОБА сервиса в /opt/mercant/target/release/
systemctl restart mercant-backend mercant-bot
```

ВАЖНО: systemd уже указывает на /opt/mercant/target/release/ — не собирай внутри bot/ или backend/ по отдельности (бинарники окажутся в подкаталогах, а сервис будет гонять старый).

Проверка что работает СВЕЖЕЕ: `grep -c XTR /opt/mercant/target/release/mercant-bot` → должно быть >0.

## Миграции БД

Применяюся сами при старте бэкенда (sqlx::migrate!). Если бэкенд падает с «migration ... has been modified»:
```bash
sudo -u postgres psql mercant -c "DELETE FROM _sqlx_migrations WHERE version = N;"   # N = номер миграции
systemctl restart mercant-backend
```

## Полезные проверки живости

```bash
curl http://127.0.0.1:8080/health                              # ok = бэкенд жив
curl https://mercant.fun/api/health                            # то же снаружи
sudo -u postgres psql mercant -c 'SELECT username FROM users;' # кто зареган
tail -5 /opt/mercant/backups/backup.log                        # бэкапы идут?
```

## Агент (я) управляю сервером сам

`ssh -i ~/.ssh/mercant_deploy root@85.92.158.204 '<команда>'` — ключ лежит у агента на диске, владельцу ничего вводить не надо. «Connection reset port 22» = анти-брутфорс кулдаун, подождать 5-10 минут.
