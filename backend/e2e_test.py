#!/usr/bin/env python3
"""E2E-тест MERCANT: полный путь игрока через реальный API (авторизация подписанным initData)."""
import hmac, hashlib, time, json, urllib.request, urllib.parse, re, sys

BASE = 'http://127.0.0.1:8080'

def bot_token():
    for l in open('/opt/mercant/backend/.env'):
        if l.startswith('TELEGRAM_BOT_TOKEN='):
            m = re.search(r'[0-9]+:[A-Za-z0-9_-]{30,}', l)
            if m:
                return m.group(0)
    raise SystemExit('токен не найден в backend/.env')

TOK = bot_token()
SVC = [l.split('=',1)[1].strip() for l in open('/opt/mercant/backend/.env') if l.startswith('SERVICE_API_KEY=')][0]
PASS = []

def check(name, cond, extra=''):
    PASS.append((name, bool(cond)))
    print(('OK ' if cond else 'FAIL'), name, extra)

def api(method, path, body=None, init_data=None, extra_headers=None):
    headers = {'Content-Type': 'application/json'}
    if extra_headers: headers.update(extra_headers)
    if init_data:
        headers['X-Init-Data'] = init_data
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + path, data, headers, method=method)
    try:
        r = urllib.request.urlopen(req, timeout=10)
        return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {'raw': raw}

def sign(user, token, auth_date=None):
    ad = auth_date or int(time.time())
    enc = urllib.parse.quote(json.dumps(user, separators=(',', ':')), safe='')
    qid = 'AAe2e' + str(ad)
    pairs = [f'auth_date={ad}', f'query_id={qid}', f'user={enc}']
    check_str = '\n'.join(sorted(pairs))
    secret = hmac.new(b'WebAppData', token.encode(), hashlib.sha256).digest()
    h = hmac.new(secret, check_str.encode(), hashlib.sha256).hexdigest()
    return '&'.join(pairs) + f'&hash={h}'

USER = {"id": 777000001, "first_name": "Тестер", "username": "test_user", "language_code": "ru"}
IDATA = sign(USER, TOK)
OLD_IDATA = sign(USER, TOK, auth_date=int(time.time()) - 7200)

# 1. Авторизация подписанным initData
code, resp = api('POST', '/auth/initdata', {'init_data': IDATA})
check('авторизация initData', code == 200 and resp.get('internal_user_id'), str(resp)[:120])
UID = resp['internal_user_id']

# 2. Казино отклоняет протухшую сессию (старше часа)
code, _ = api('POST', '/casino/case/open', {}, OLD_IDATA)
check('анти-накрутка: протухшая сессия → 401', code == 401, f'code={code}')

# 3. Стартовый капитал (админский эндпоинт, используется как «выдача основателю»)
code, b0 = api('GET', f'/balances/{UID}')
b0 = b0.get('cr', 0)
code, resp = api('POST', '/balances/credit', {'user_id': UID, 'amount': 5000, 'description': 'стартовый капитал'}, None, {'X-Service-Key': SVC})
check('стартовый капитал +5000 CR', code == 200, str(resp)[:120])

# 4. Баланс вырос ровно на 5000
code, resp = api('GET', f'/balances/{UID}')
check(f'баланс = {b0 + 5000}', code == 200 and resp.get('cr') == b0 + 5000, str(resp))

# 5. NPC-магазин не пуст
code, shop = api('GET', '/npc/shop')
check('NPC-магазин не пуст', code == 200 and len(shop) > 0, f'{len(shop)} предметов')

# 6. Покупка самого дешёвого предмета
cheap = min(shop, key=lambda i: i['price_cr'])
code, resp = api('POST', '/npc/buy', {'user_id': UID, 'item_id': cheap['item_id']}, IDATA)
ok_buy = code == 200 and resp.get('item_instance')
check(f"покупка у NPC «{cheap['name']}» за {cheap['price_cr']} CR", ok_buy, str(resp)[:150])
instance = resp.get('item_instance', {})
balance_now = resp.get('balance_after_cr', 0)
check('баланс уменьшился ровно на цену', balance_now == b0 + 5000 - cheap['price_cr'], f'{balance_now}')

# 7. Предмет в инвентаре
code, inv = api('GET', f'/inventory/{UID}')
check('предмет в инвентаре', code == 200 and any(i['item_name'] == cheap['name'] for i in inv), f'{len(inv)} шт')

# 8. Выставление на рынок
price = cheap['price_cr'] + 200
code, listing = api('POST', '/marketplace/listings', {'seller_id': UID, 'item_instance_id': instance['id'], 'price': price}, IDATA)
check('лот выставлен на рынок', code == 200 and listing.get('id'), str(listing)[:120])

# 9. Отмена лота — предмет возвращается и не числится выставленным
code, _ = api('POST', f"/marketplace/listings/{listing['id']}/cancel", {'seller_id': UID}, IDATA)
code, inv2 = api('GET', f'/inventory/{UID}')
check('после отмены лота предмет свободен', code == 200 and not any(i['is_listed'] for i in inv2))

# 10. Казино-краш: старт раунда
code, r = api('POST', '/casino/crash/start', {'bet': 100}, IDATA)
check('краш: раунд стартовал', code == 200 and r.get('round_id') and r.get('crash_at', 0) >= 1.0, f'crash_at={r.get("crash_at")}')
bal_before = r.get('balance_after', 0)
check('ставка 100 CR списана', bal_before == balance_now - 100, f'{bal_before}')

# 11. Анти-абьюз: немедленный второй раунд отклонён
code, _ = api('POST', '/casino/crash/start', {'bet': 100}, IDATA)
check('анти-абьюз: второй активный раунд отклонён', code == 400, f'code={code}')

# 11b. Завершаем активный раунд кэшаутом (если точка краша > 1.0 — выигрыш)
code, c = api('POST', f"/casino/crash/{r['round_id']}/cashout", {}, IDATA)
if r['crash_at'] > 1.0:
    check('краш: кэшаут выигран', code == 200 and c.get('won') and c.get('payout', 0) >= 100, f'x{c.get("multiplier")} +{c.get("payout")}')
else:
    check('краш: мгновенный краш 1.00 — кэшаут честно проигран', code == 200 and not c.get('won'), f'x{c.get("multiplier")}')

# 12. Лимит ставки сверху (после кулдауна)
time.sleep(2.3)
code, _ = api('POST', '/casino/crash/start', {'bet': 99999}, IDATA)
check('анти-абьюз: ставка 99999 отклонена (лимит 5000)', code == 400, f'code={code}')

# 13. Повторный раунд после кулдауна: старт → кэшаут
code, r = api('POST', '/casino/crash/start', {'bet': 100}, IDATA)
if code == 200:
    code2, c = api('POST', f"/casino/crash/{r['round_id']}/cashout", {}, IDATA)
    if r['crash_at'] > 1.0:
        check('краш: кэшаут выигран', code2 == 200 and c.get('won') and c.get('payout', 0) >= 100, f'x{c.get("multiplier")} +{c.get("payout")}')
        check('баланс вырос после выигрыша', c.get('balance_after', 0) > r['balance_after'], f"{r['balance_after']} → {c.get('balance_after')}")
    else:
        check('краш: мгновенный краш 1.00 — кэшаут честно проигран', code2 == 200 and not c.get('won'), f'x{c.get("multiplier")}')
else:
    check('краш: повторный раунд после кулдауна', False, f'code={code}')

# 14. Кейс: открытие и сверка баланса
code, bal = api('GET', f'/balances/{UID}')
before = bal['cr']
code, c = api('POST', '/casino/case/open', {}, IDATA)
ok_case = code == 200 and (c.get('cr') is not None or c.get('item_name'))
check('кейс открылся', ok_case, str(c)[:140])
code, bal = api('GET', f'/balances/{UID}')
if c.get('kind') == 'cr':
    check(f"кейс: +{c['cr']} CR сходится с балансом", bal['cr'] == before - 300 + c['cr'], f'{before} → {bal["cr"]}')
else:
    check('кейс: легендарный предмет выдан', c.get('item_name') is not None, c.get('item_name'))

# 15. Подделка личности: казино без подписанной сессии не работает
code, _ = api('POST', '/casino/crash/start', {'bet': 100})
check('анти-накрутка: казино без X-Init-Data закрыто', code in (400, 401), f'code={code}')

# 16. Лидерборд жив
code, lb = api('GET', '/auth/leaderboard')
check('лидерборд отвечает', code == 200 and len(lb) > 0, f'{len(lb)} игроков')

print()
fails = [p for p in PASS if not p[1]]
print(f'ИТОГ: {len(PASS) - len(fails)}/{len(PASS)} проверок пройдено')
for name, ok in PASS:
    if not ok:
        print('  ПРОВАЛЕНО:', name)
sys.exit(1 if fails else 0)
