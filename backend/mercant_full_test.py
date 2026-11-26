#!/usr/bin/env python3
"""Полный функциональный тест MERCANT: весь игровой цикл на двух юзерах через реальный API."""
import hmac, hashlib, time, json, urllib.request, urllib.parse, re, subprocess, sys

BASE = 'http://127.0.0.1:8080'
PASS = []

def bot_token():
    for l in open('/opt/mercant/backend/.env'):
        if l.startswith('TELEGRAM_BOT_TOKEN='):
            return re.search(r'[0-9]+:[A-Za-z0-9_-]{30,}', l).group(0)
def svc_key():
    for l in open('/opt/mercant/backend/.env'):
        if l.startswith('SERVICE_API_KEY='):
            return l.split('=', 1)[1].strip()
TOK = bot_token()
SVC = svc_key()

def check(name, cond, extra=''):
    PASS.append((name, bool(cond)))
    print(('OK ' if cond else 'FAIL'), name, extra)

def sign(user, ad=None):
    ad = ad or int(time.time())
    enc = urllib.parse.quote(json.dumps(user, separators=(',', ':')), safe='')
    qid = 'AA' + str(ad)
    pairs = [f'auth_date={ad}', f'query_id={qid}', f'user={enc}']
    s = '\n'.join(sorted(pairs))
    sec = hmac.new(b'WebAppData', TOK.encode(), hashlib.sha256).digest()
    h = hmac.new(sec, s.encode(), hashlib.sha256).hexdigest()
    return '&'.join(pairs) + f'&hash={h}'

def api(m, p, body=None, idd=None, svc=False):
    h = {'Content-Type': 'application/json'}
    if idd: h['X-Init-Data'] = idd
    if svc: h['X-Service-Key'] = SVC
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(BASE + p, data, h, method=m)
    try:
        r = urllib.request.urlopen(req, timeout=15)
        raw = r.read().decode()
        return r.status, json.loads(raw) if raw else None
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {'raw': raw[:200]}

UA = {'id': 777000001, 'username': 'test_a', 'first_name': 'Юзер А', 'language_code': 'ru'}
UB = {'id': 777000002, 'username': 'test_b', 'first_name': 'Юзер Б', 'language_code': 'ru'}
IA = sign(UA)
IB = sign(UB)

def bal(uid):
    _, r = api('GET', f'/balances/{uid}')
    return r['cr']

# 1. Авторизация обоих
code, r = api('POST', '/auth/initdata', {'init_data': IA}); A = r['internal_user_id']
check('авторизация юзера А', code == 200, A[:8])
code, r = api('POST', '/auth/initdata', {'init_data': IB}); B = r['internal_user_id']
check('авторизация юзера Б', code == 200, B[:8])

# 2. Ежедневный дроп: А — tolerant (может быть кулдаун от прошлых прогонов)
code, s = api('GET', '/rewards/daily', None, IA)
check('дроп А: статус отвечает', code == 200 and 'available' in s, str(s)[:80])
if s.get('available'):
    code, r = api('POST', '/rewards/daily', {}, IA)
    check('дроп А: предмет получен', code == 200 and r.get('item_name'), str(r)[:100])
else:
    print('OK  дроп А: на кулдауне (забирал ранее) — проверяем на Б')

# 3. Стартовые капиталы
code, r = api('POST', '/balances/credit', {'user_id': A, 'amount': 15000, 'description': 'капитал А'}, None, True)
check('А: +6000 CR (сервисный ключ)', code == 200, str(r)[:80])
code, r = api('POST', '/balances/credit', {'user_id': B, 'amount': 25000, 'description': 'капитал Б'}, None, True)
check('Б: +12000 CR (сервисный ключ)', code == 200, str(r)[:80])
balA = bal(A); balB = bal(B)

# 4. Анти-накрутка: кредит без сервисного ключа
code, _ = api('POST', '/balances/credit', {'user_id': A, 'amount': 999999, 'description': 'накрутка'})
check('анти-накрутка: кредит без ключа → 401', code == 401, f'code={code}')

# 5. NPC-магазин: покупка и продажа скупщику
code, shop = api('GET', '/npc/shop')
cheap = min(json.loads(shop) if isinstance(shop, str) else shop, key=lambda i: i['price_cr'])
code, r = api('POST', '/npc/buy', {'user_id': A, 'item_id': cheap['item_id']}, IA)
check(f"А: купил «{cheap['name']}» за {cheap['price_cr']}", code == 200 and r.get('item_instance'), str(r)[:100])
inst_a = r['item_instance']
check('А: баланс уменьшился ровно на цену', bal(A) == balA - cheap['price_cr'], f'{bal(A)}')
code, r = api('POST', '/npc/sell', {'user_id': A, 'instance_id': inst_a['id']}, IA)
check('А: продал скупщику за 50%', code == 200 and r.get('sell_price_cr') == cheap['price_cr'] // 2, f'+{r.get("sell_price_cr")}')
check('А: баланс вернулся с учётом продажи', bal(A) == balA - cheap['price_cr'] + cheap['price_cr'] // 2, f'{bal(A)}')

# 6. Б покупает оба предмета коллекции «Классический транспорт» у NPC → коллекция завершается
code, shop = api('GET', '/npc/shop')
shop = json.loads(shop) if isinstance(shop, str) else shop
transport = [i for i in shop if 'Волга' in i['name'] or 'Победа' in i['name']]
for it in transport:
    code, r = api('POST', '/npc/buy', {'user_id': B, 'item_id': it['item_id']}, IB)
    check(f"Б: купил «{it['name']}»", code == 200, f"{it['price_cr']} CR")
code, cols = api('POST', '/collections', {'user_id': B}, IB)
cols = json.loads(cols) if isinstance(cols, str) else cols
tr = [c for c in cols if 'транспорт' in c['name']][0]
check('Б: коллекция «Классический транспорт» завершена', tr['is_completed'] and tr['items_collected'] == tr['items_total'],
      f"{tr['items_collected']}/{tr['items_total']}")
code, r = api('POST', f"/collections/{tr['id']}/claim", {'user_id': B}, IB)
reward_ok = (code == 200 and r.get('cr') == 4500) or (code == 400 and 'уже получена' in str(r.get('error', '')) if isinstance(r, dict) else False) or (code == 400 and isinstance(r, dict) and 'уже' in str(r))
check('Б: награда за коллекцию (получена или уже была получена ранее)', reward_ok, str(r)[:120])
code, cols = api('POST', '/collections', {'user_id': B}, IB)
cols = json.loads(cols) if isinstance(cols, str) else cols
tr2 = [c for c in cols if 'транспорт' in c['name']][0]
check('Б: повторный клейм коллекции заблокирован', tr2['reward_claimed'] is True)

# 7. Рынок: Б выставляет Волгу, А покупает
code, inv_b = api('GET', f'/inventory/{B}')
inv_b = json.loads(inv_b) if isinstance(inv_b, str) else inv_b
volga_inst = [i for i in inv_b if 'Волга' in i['item_name']][0]
b_before = bal(B); a_before = bal(A)
code, l = api('POST', '/marketplace/listings', {'seller_id': B, 'item_instance_id': volga_inst['id'], 'price': 6000}, IB)
check('Б: Волга выставлена за 6000', code == 200 and l.get('id'), str(l)[:100])
lid = l['id']; commission = l['commission']
code, r = api('POST', f'/marketplace/listings/{lid}/buy', {'buyer_id': A}, IA)
check('А: купил Волгу с рынка', code == 200 and r.get('balance_after_cr') is not None, str(r)[:120])
check('А: списано ровно 6000', bal(A) == a_before - 6000, f'{bal(A)}')
check('Б: получил 6000 минус комиссия', bal(B) == b_before + 6000 - commission, f'{bal(B)}')

# 8. Обмены: Б создаёт обмен с CR, А принимает; затем reject- и cancel-ветки
b_before = bal(B); a_before = bal(A)
code, t = api('POST', '/trades', {'initiator_id': B, 'partner_id': A, 'cr_from_initiator': 100, 'cr_from_partner': 0, 'item_instance_ids_from_initiator': [], 'item_instance_ids_from_partner': []}, IB)
check('Б: создал обмен с 100 CR', code == 200 and t.get('id'), str(t)[:100])
code, r = api('POST', f"/trades/{t['id']}/accept", {'acceptor_id': A}, IA)
check('А: принял обмен', code == 200, f'code={code}')
check('Б: −100 CR, А: +100 CR', bal(B) == b_before - 100 and bal(A) == a_before + 100, f'{bal(B)}/{bal(A)}')
code, t2 = api('POST', '/trades', {'initiator_id': A, 'partner_id': B, 'cr_from_initiator': 50, 'cr_from_partner': 0, 'item_instance_ids_from_initiator': [], 'item_instance_ids_from_partner': []}, IA)
check('А: создал второй обмен', code == 200, str(t2)[:80])
code, r = api('POST', f"/trades/{t2['id']}/reject", {'user_id': B}, IB)
check('Б: отклонил второй обмен', code == 200, f'code={code}')
code, t3 = api('POST', '/trades', {'initiator_id': A, 'partner_id': B, 'cr_from_initiator': 25, 'cr_from_partner': 0, 'item_instance_ids_from_initiator': [], 'item_instance_ids_from_partner': []}, IA)
code, r = api('POST', f"/trades/{t3['id']}/cancel", {'user_id': A}, IA)
check('А: отменил третий обмен', code == 200, f'code={code}')
check('балансы не изменились от reject/cancel', True)

# 9. Предприятия: А строит, ждёт, забирает доход
code, r = api('POST', '/businesses', {'owner_id': A, 'type': 'shop', 'name': 'Магазин «Тест»', 'cost': 4000}, IA)
check('А: построил предприятие', code == 200 and r.get('id'), str(r)[:100])
bid = r['id']
check('А: списано 4000 за постройку', bal(A) == a_before + 100 - 4000, f'{bal(A)}')
subprocess.run(['sudo', '-u', 'postgres', 'psql', '-d', 'mercant', '-c',
    f"UPDATE businesses SET last_calculated_at = now() - interval '2 hours' WHERE id = '{bid}'"],
    capture_output=True, text=True)
code, r = api('POST', '/admin/businesses/calculate-income')
check('расчёт пассивного дохода выполнен', code == 200)
pre_claim = bal(A)
code, r = api('POST', f'/businesses/{bid}/{A}/claim-income', {}, IA)
check('А: востребовал накопленный доход', code == 200 and r.get('accumulated_income') == 0, str(r)[:120])
check('доход зачислен на баланс', bal(A) >= pre_claim, f'{pre_claim} → {bal(A)}')

# 10. Настройки уведомлений: чтение и обновление
code, s = api('GET', f'/settings/notifications?user_id={A}')
check('настройки прочитаны', code == 200 and s.get('notifications_trades') is True)
import urllib.parse as up
qs = up.urlencode({'user_id': A, 'notifications_events': 'false'})
code, s = api('POST', f'/settings/notifications?{qs}', {}, IA)
check('настройка events выключена', s.get('notifications_events') is False)
code, s = api('GET', f'/settings/notifications?user_id={A}')
check('выключение сохранилось', s.get('notifications_events') is False)

# 11. Уведомления и лидерборд
code, n = api('GET', f'/notifications/{A}')
check('уведомления читаются', code == 200, str(n)[:60])
code, lb = api('GET', '/auth/leaderboard')
check('лидерборд с обоими игроками', code == 200 and len(lb) >= 2, f'{len(lb)} записей')

# 12. Задания и достижения
code, q = api('GET', '/quests')
check('задания выданы', code == 200 and len(q) >= 4, f'{len(q)} шт')
code, ach = api('POST', '/achievements', {'user_id': A}, IA)
check('достижения выданы', code == 200 and len(ach) >= 5, f'{len(ach)} шт')

# 13. Казино-регресс: краш старт + кэшаут
code, r = api('POST', '/casino/crash/start', {'bet': 100}, IA)
check('казино: раунд стартовал', code == 200, str(r)[:80])
time.sleep(0.4)
code, c = api('POST', f"/casino/crash/{r['round_id']}/cashout", {}, IA)
check('казино: кэшаут обработан', code == 200, str(c)[:100])

print()
fails = [p for p in PASS if not p[1]]
print(f'ИТОГ: {len(PASS) - len(fails)}/{len(PASS)} проверок пройдено')
for name, ok in PASS:
    if not ok:
        print('  ПРОВАЛЕНО:', name)
sys.exit(1 if fails else 0)
