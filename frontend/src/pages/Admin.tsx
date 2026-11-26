import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, Sheet } from '../components';
import {
  adminAdjustBalance,
  adminBanUser,
  adminBroadcast,
  adminCancelGiveaway,
  adminClearLogs,
  adminCreateGiveaway,
  adminCreatePromo,
  adminFinishGiveaway,
  adminGetStats,
  adminGiveItem,
  adminListBugReports,
  adminListGiveaways,
  adminListLogs,
  adminListPromos,
  adminListUsers,
  adminPublishGiveaway,
  adminPublishPromo,
  adminRejectBugReport,
  adminRewardBugReport,
  adminTogglePromo,
  adminUpdateChannel,
  getItems,
  type AdminBugReport,
  type AdminPromoRow,
  type AdminStats,
  type AdminUserRow,
  type BroadcastResult,
  type ErrorLogRow,
  type GiveawayPublic,
  type Item,
} from '../lib/api';
import { fmt, timeAgo, timeLeft } from '../lib/format';
import { go } from '../lib/nav';
import { useUserStore } from '../stores/user';
import { toast } from '../stores/toast';
import {
  IconAlert,
  IconBell,
  IconCheck,
  IconClose,
  IconCoins,
  IconCrown,
  IconInfo,
  IconSearch,
  IconSliders,
  IconSparkle,
  IconTag,
  IconUsers,
} from '../lib/icons';

type Tab = 'overview' | 'users' | 'promos' | 'giveaways' | 'broadcast' | 'logs' | 'bugs';

const BOT_USERNAME = 'mercanteebot';

function randomPromoCode(): string {
  const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  let out = 'MERC-';
  for (let i = 0; i < 6; i++) {
    out += chars[Math.floor(Math.random() * chars.length)];
  }
  return out;
}

export default function Admin() {
  const { user } = useUserStore();
  const [tab, setTab] = createSignal<Tab>('overview');

  // Overview + channel settings
  const [stats, setStats] = createSignal<AdminStats | null>(null);
  const [channelId, setChannelId] = createSignal('');
  const [channelLink, setChannelLink] = createSignal('');
  const [savingCh, setSavingCh] = createSignal(false);

  // Users
  const [userQuery, setUserQuery] = createSignal('');
  const [users, setUsers] = createSignal<AdminUserRow[]>([]);
  const [loadingUsers, setLoadingUsers] = createSignal(false);
  const [selectedUser, setSelectedUser] = createSignal<AdminUserRow | null>(null);
  const [deltaCr, setDeltaCr] = createSignal('');
  const [deltaReason, setDeltaReason] = createSignal('');
  const [catalog, setCatalog] = createSignal<Item[]>([]);
  const [giveItemId, setGiveItemId] = createSignal('');
  const [banReason, setBanReason] = createSignal('');
  const [busyUserAction, setBusyUserAction] = createSignal(false);

  // Promos
  const [promos, setPromos] = createSignal<AdminPromoRow[]>([]);
  const [pCode, setPCode] = createSignal('');
  const [pType, setPType] = createSignal<'cr' | 'stars_discount'>('cr');
  const [pAmount, setPAmount] = createSignal('500');
  const [pPct, setPPct] = createSignal('20');
  const [pMaxUses, setPMaxUses] = createSignal('50');
  const [pTtlHours, setPTtlHours] = createSignal('48');
  const [pSub, setPSub] = createSignal(true);
  const [creatingPromo, setCreatingPromo] = createSignal(false);
  const [lastPromoPost, setLastPromoPost] = createSignal<string | null>(null);

  // Giveaways
  const [giveaways, setGiveaways] = createSignal<GiveawayPublic[]>([]);
  const [gTitle, setGTitle] = createSignal('');
  const [gDesc, setGDesc] = createSignal('');
  const [gPrizeType, setGPrizeType] = createSignal<'cr' | 'item' | 'premium_month'>('cr');
  const [gPrizeCr, setGPrizeCr] = createSignal('2500');
  const [gPrizeItemId, setGPrizeItemId] = createSignal('');
  const [gWinners, setGWinners] = createSignal('1');
  const [gHours, setGHours] = createSignal('24');
  const [gSub, setGSub] = createSignal(true);
  const [creatingGw, setCreatingGw] = createSignal(false);
  const [lastGwPost, setLastGwPost] = createSignal<string | null>(null);

  // Bugs
  const [bugs, setBugs] = createSignal<AdminBugReport[]>([]);
  const [rewardInputs, setRewardInputs] = createSignal<Record<string, string>>({});
  const [busyBugId, setBusyBugId] = createSignal<string | null>(null);

  // Autopost flags
  const [pPublish, setPPublish] = createSignal(false);
  const [gPublish, setGPublish] = createSignal(false);

  // Broadcast
  const [bcText, setBcText] = createSignal('');
  const [bcBtn, setBcBtn] = createSignal(true);
  const [bcConfirm, setBcConfirm] = createSignal(false);
  const [bcBusy, setBcBusy] = createSignal(false);
  const [bcResult, setBcResult] = createSignal<BroadcastResult | null>(null);

  // Logs
  const [logs, setLogs] = createSignal<ErrorLogRow[]>([]);
  const [logsFilter, setLogsFilter] = createSignal<'all' | 'radar' | '500' | 'frontend' | 'bot'>('all');
  const [loadingLogs, setLoadingLogs] = createSignal(false);

  const loadStats = () => {
    adminGetStats()
      .then((s) => {
        setStats(s);
        setChannelId(s.channel_id);
        setChannelLink(s.channel_link);
      })
      .catch((e) => toast(e instanceof Error ? e.message : 'Нет доступа к админке', 'err'));
  };

  const loadUsers = (q = userQuery()) => {
    setLoadingUsers(true);
    adminListUsers(q)
      .then(setUsers)
      .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка загрузки игроков', 'err'))
      .finally(() => setLoadingUsers(false));
  };

  const loadPromos = () => {
    adminListPromos()
      .then(setPromos)
      .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка загрузки промокодов', 'err'));
  };

  const loadGiveaways = () => {
    adminListGiveaways()
      .then(setGiveaways)
      .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка загрузки розыгрышей', 'err'));
  };

  const loadBugs = () => {
    adminListBugReports()
      .then(setBugs)
      .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка загрузки отчётов', 'err'));
  };

  const loadLogs = (f = logsFilter()) => {
    setLoadingLogs(true);
    const src = f === 'frontend' ? 'frontend' : f === 'bot' ? 'bot' : f === 'radar' ? 'radar' : '';
    const minSt = f === '500' ? 500 : undefined;
    adminListLogs(src, minSt)
      .then(setLogs)
      .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка загрузки логов', 'err'))
      .finally(() => setLoadingLogs(false));
  };

  onMount(() => {
    if (!user().is_admin) return;
    loadStats();
    getItems()
      .then((items) => {
        setCatalog(items);
        if (items.length > 0) {
          setGiveItemId(items[0].id);
          setGPrizeItemId(items[0].id);
        }
      })
      .catch(() => {});
  });

  const switchTab = (t: Tab) => {
    setTab(t);
    if (t === 'overview') loadStats();
    if (t === 'users' && users().length === 0) loadUsers('');
    if (t === 'promos') loadPromos();
    if (t === 'giveaways') loadGiveaways();
    if (t === 'bugs') loadBugs();
    if (t === 'logs') loadLogs();
  };

  const copyText = (text: string, msg = 'Скопировано в буфер') => {
    navigator.clipboard?.writeText(text).then(() => toast(msg, 'ok')).catch(() => toast('Не удалось скопировать', 'err'));
  };

  const saveChannel = async () => {
    setSavingCh(true);
    try {
      const res = await adminUpdateChannel(channelId(), channelLink());
      setChannelId(res.channel_id);
      setChannelLink(res.channel_link);
      toast('Настройки канала сохранены', 'ok');
      loadStats();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка сохранения канала', 'err');
    }
    setSavingCh(false);
  };

  const applyBalance = async (sign: 1 | -1) => {
    const target = selectedUser();
    const amt = parseInt(deltaCr(), 10);
    if (!target || !Number.isFinite(amt) || amt <= 0) {
      return toast('Укажи положительную сумму CR', 'err');
    }
    setBusyUserAction(true);
    try {
      const res = await adminAdjustBalance(target.id, sign * amt, deltaReason().trim());
      toast(`Новый баланс: ${fmt(res.cr)} CR`, 'ok');
      setSelectedUser({ ...target, cr: res.cr });
      setDeltaCr('');
      setDeltaReason('');
      loadUsers();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось изменить баланс', 'err');
    }
    setBusyUserAction(false);
  };

  const giveItemNow = async () => {
    const target = selectedUser();
    if (!target || !giveItemId()) return;
    setBusyUserAction(true);
    try {
      const res = await adminGiveItem(target.id, giveItemId());
      toast(`Выдан предмет «${res.item_name}»`, 'ok');
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось выдать предмет', 'err');
    }
    setBusyUserAction(false);
  };

  const toggleBanNow = async () => {
    const target = selectedUser();
    if (!target) return;
    setBusyUserAction(true);
    try {
      const next = !target.is_banned;
      await adminBanUser(target.id, next, banReason().trim() || undefined);
      toast(next ? 'Игрок заблокирован' : 'Игрок разблокирован', 'ok');
      setSelectedUser({ ...target, is_banned: next, ban_reason: next ? banReason().trim() : null });
      loadUsers();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось обновить бан', 'err');
    }
    setBusyUserAction(false);
  };

  const createPromoNow = async () => {
    const c = pCode().trim().toUpperCase();
    if (c.length < 3) return toast('Код минимум 3 символа', 'err');
    setCreatingPromo(true);
    try {
      const maxU = Math.max(0, parseInt(pMaxUses(), 10) || 0);
      const ttl = parseInt(pTtlHours(), 10);
      const created = await adminCreatePromo({
        code: c,
        reward_type: pType(),
        amount_cr: pType() === 'cr' ? parseInt(pAmount(), 10) || 0 : 0,
        discount_pct: pType() === 'stars_discount' ? parseInt(pPct(), 10) || 0 : 0,
        max_uses: maxU,
        ttl_hours: Number.isFinite(ttl) && ttl > 0 ? ttl : null,
        require_channel_sub: pSub(),
        publish_to_channel: pPublish(),
      });
      toast(`Промокод ${created.code} создан!`, 'ok');
      const rewardLine =
        created.reward_type === 'cr'
          ? `💰 Награда: +${fmt(created.amount_cr)} CR`
          : `⭐ Скидка: -${created.discount_pct}% на покупку за Stars (/topup или /premium)`;
      const usesLine = created.max_uses > 0 ? `📦 Активаций: ${created.max_uses}` : '📦 Активаций: без лимита';
      setLastPromoPost(
        `🎁 Новый промокод MERCANT!\n\nКод: \`${created.code}\`\n${rewardLine}\n${usesLine}\n\nВводи в Mini App → События или командой /promo ${created.code} в @${BOT_USERNAME}`,
      );
      setPCode('');
      loadPromos();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось создать промокод', 'err');
    }
    setCreatingPromo(false);
  };

  const togglePromoNow = async (id: string) => {
    try {
      const updated = await adminTogglePromo(id);
      toast(updated.is_active ? 'Промокод включён' : 'Промокод отключён');
      loadPromos();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка', 'err');
    }
  };

  const createGiveawayNow = async () => {
    if (gTitle().trim().length < 3) return toast('Введи название розыгрыша', 'err');
    setCreatingGw(true);
    try {
      const created = await adminCreateGiveaway({
        title: gTitle().trim(),
        description: gDesc().trim(),
        prize_type: gPrizeType(),
        prize_cr: gPrizeType() === 'cr' ? parseInt(gPrizeCr(), 10) || 0 : 0,
        prize_item_id: gPrizeType() === 'item' ? gPrizeItemId() : null,
        winners_count: Math.max(1, parseInt(gWinners(), 10) || 1),
        duration_hours: Math.max(1, parseInt(gHours(), 10) || 24),
        require_channel_sub: gSub(),
        publish_to_channel: gPublish(),
      });
      toast('Розыгрыш создан!', 'ok');
      const prizeTxt =
        created.prize_type === 'cr'
          ? `${fmt(created.prize_cr)} CR`
          : created.prize_type === 'item'
            ? `Предмет «${created.prize_item_name ?? 'Награда'}»`
            : 'Premium на 30 дней';
      setLastGwPost(
        `🎉 РОЗЫГРЫШ MERCANT: ${created.title}\n\n${created.description ? created.description + '\n\n' : ''}🏆 Приз: ${prizeTxt}\n👥 Победителей: ${created.winners_count}\n⏳ Итоги через ${gHours()} ч.\n\n👉 Участвовать: https://t.me/${BOT_USERNAME}?start=gw_${created.id}\n(или в Mini App → События)`,
      );
      setGTitle('');
      setGDesc('');
      loadGiveaways();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось создать розыгрыш', 'err');
    }
    setCreatingGw(false);
  };

  const finishGwNow = async (id: string) => {
    try {
      const res = await adminFinishGiveaway(id);
      toast(`Итоги подведены! Победители: ${res.winners.length ? res.winners.join(', ') : 'участников нет'}`, 'ok');
      loadGiveaways();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка завершения', 'err');
    }
  };

  const cancelGwNow = async (id: string) => {
    try {
      await adminCancelGiveaway(id);
      toast('Розыгрыш отменён');
      loadGiveaways();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка отмены', 'err');
    }
  };

  const rewardBugNow = async (id: string) => {
    const cr = parseInt(rewardInputs()[id] || '500', 10);
    if (!Number.isFinite(cr) || cr <= 0) return toast('Укажи сумму награды CR', 'err');
    setBusyBugId(id);
    try {
      await adminRewardBugReport(id, cr);
      toast(`Награда ${fmt(cr)} CR выдана!`, 'ok');
      loadBugs();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка выдачи награды', 'err');
    }
    setBusyBugId(null);
  };

  const rejectBugNow = async (id: string) => {
    setBusyBugId(id);
    try {
      await adminRejectBugReport(id);
      toast('Отчёт отклонён');
      loadBugs();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка', 'err');
    }
    setBusyBugId(null);
  };

  return (
    <div class="page">
      <Show
        when={user().is_admin}
        fallback={
          <EmptyState
            icon={<IconCrown size={28} />}
            title="Доступ запрещён"
            note="Админ-панель доступна только владельцам проекта по их числовому Telegram ID."
            action={<Button variant="primary" onClick={() => go('/')}>На главную</Button>}
          />
        }
      >
        {/* Вкладки */}
        <div class="chips no-sb mb12">
          <button class="chip" classList={{ on: tab() === 'overview' }} onClick={() => switchTab('overview')}>
            <IconSliders size={14} /> Обзор
          </button>
          <button class="chip" classList={{ on: tab() === 'users' }} onClick={() => switchTab('users')}>
            <IconUsers size={14} /> Игроки
          </button>
          <button class="chip" classList={{ on: tab() === 'promos' }} onClick={() => switchTab('promos')}>
            <IconTag size={14} /> Промокоды
          </button>
          <button class="chip" classList={{ on: tab() === 'giveaways' }} onClick={() => switchTab('giveaways')}>
            <IconSparkle size={14} /> Розыгрыши
          </button>
          <button class="chip" classList={{ on: tab() === 'broadcast' }} onClick={() => switchTab('broadcast')}>
            <IconBell size={14} /> Рассылка
          </button>
          <button class="chip" classList={{ on: tab() === 'logs' }} onClick={() => switchTab('logs')}>
            <IconInfo size={14} /> Логи
          </button>
          <button class="chip" classList={{ on: tab() === 'bugs' }} onClick={() => switchTab('bugs')}>
            <IconAlert size={14} /> Баги
          </button>
        </div>

        {/* 1. ОБЗОР И КАНАЛ */}
        <Show when={tab() === 'overview'}>
          <Show when={stats()} fallback={<div class="sk" style={{ height: '140px', 'border-radius': '18px' }} />}>
            {(s) => (
              <div style={{ display: 'grid', 'grid-template-columns': '1fr 1fr', gap: '8px' }}>
                <Card tight>
                  <div class="stat-l">Игроков</div>
                  <div class="stat-v mt4">{fmt(s().users_total)}</div>
                  <div class="small dim mt4">за 24ч: {s().users_active_24h}</div>
                </Card>
                <Card tight>
                  <div class="stat-l">CR в экономике</div>
                  <div class="stat-v mt4" style={{ color: 'var(--gold-2)' }}>{fmt(s().total_cr)}</div>
                  <div class="small dim mt4">лотов на рынке: {s().active_listings}</div>
                </Card>
                <Card tight>
                  <div class="stat-l">Промокоды / Розыгр.</div>
                  <div class="stat-v mt4">{s().active_promos} / {s().active_giveaways}</div>
                  <div class="small dim mt4">предметов: {fmt(s().items_instances_total)}</div>
                </Card>
                <Card tight>
                  <div class="stat-l">Открытых багов</div>
                  <div class="stat-v mt4" style={{ color: s().open_bug_reports > 0 ? 'var(--gold)' : undefined }}>
                    {s().open_bug_reports}
                  </div>
                  <div class="small dim mt4">ID: {user().telegram_id}</div>
                </Card>
              </div>
            )}
          </Show>

          <Card hero class="mt12">
            <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>Telegram-канал для проверки подписки</div>
            <div class="small dim mt4" style={{ 'line-height': 1.45 }}>
              Укажите @username канала (или ID -100...). Бот должен быть добавлен в канал администратором, чтобы проверять подписку. Пока поле пустое — проверка подписки отключена.
            </div>
            <input
              class="input mt10"
              placeholder="@mercant_channel или -1001234567890"
              value={channelId()}
              onInput={(e) => setChannelId(e.currentTarget.value)}
            />
            <input
              class="input mt8"
              placeholder="Ссылка (например https://t.me/mercant_channel)"
              value={channelLink()}
              onInput={(e) => setChannelLink(e.currentTarget.value)}
            />
            <Button variant="primary" block class="mt10" disabled={savingCh()} onClick={saveChannel}>
              {savingCh() ? 'Сохраняем…' : 'Сохранить канал'}
            </Button>
          </Card>
        </Show>

        {/* 2. ИГРОКИ */}
        <Show when={tab() === 'users'}>
          <Card class="card-tight mb12">
            <div class="flex g8">
              <input
                class="input grow"
                placeholder="Ник или числовой Telegram ID"
                value={userQuery()}
                onInput={(e) => setUserQuery(e.currentTarget.value)}
                onKeyDown={(e) => e.key === 'Enter' && loadUsers()}
              />
              <Button variant="soft" icon={<IconSearch size={15} />} disabled={loadingUsers()} onClick={() => loadUsers()}>
                Найти
              </Button>
            </div>
          </Card>

          <Card class="card-tight">
            <Show when={users().length > 0} fallback={<div class="small dim center">Нажми «Найти» для загрузки игроков</div>}>
              <For each={users()}>
                {(u) => (
                  <div class="row" style={{ cursor: 'pointer' }} onClick={() => { setSelectedUser(u); setBanReason(u.ban_reason ?? ''); }}>
                    <div class="grow" style={{ 'min-width': 0 }}>
                      <div class="ellip" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>
                        {u.username ? `@${u.username}` : u.first_name ?? 'Без ника'}
                        <Show when={u.is_banned}>
                          <span class="chip-tag" style={{ '--rc': 'var(--red)', 'margin-left': '6px' }}>БАН</span>
                        </Show>
                      </div>
                      <div class="small dim">ID: {u.telegram_id} · {u.level} ур.</div>
                    </div>
                    <span class="num small" style={{ color: 'var(--gold-2)', 'font-weight': 650 }}>{fmt(u.cr)} CR</span>
                  </div>
                )}
              </For>
            </Show>
          </Card>

          <Sheet
            open={selectedUser() !== null}
            title={selectedUser() ? `${selectedUser()!.username ?? selectedUser()!.first_name ?? 'Игрок'} (${selectedUser()!.telegram_id})` : ''}
            onClose={() => setSelectedUser(null)}
          >
            <Show when={selectedUser()}>
              {(u) => (
                <div style={{ display: 'grid', gap: '12px' }}>
                  <div class="small muted">Баланс: <b style={{ color: 'var(--gold-2)' }}>{fmt(u().cr)} CR</b></div>

                  <div class="card card-tight">
                    <div class="small" style={{ 'font-weight': 700 }}>Баланс CR</div>
                    <input
                      class="input mt8"
                      type="number"
                      placeholder="Сумма CR"
                      value={deltaCr()}
                      onInput={(e) => setDeltaCr(e.currentTarget.value)}
                    />
                    <input
                      class="input mt8"
                      placeholder="Причина (необязательно)"
                      value={deltaReason()}
                      onInput={(e) => setDeltaReason(e.currentTarget.value)}
                    />
                    <div class="flex g8 mt8">
                      <Button variant="primary" class="grow" disabled={busyUserAction()} onClick={() => applyBalance(1)}>
                        + Начислить
                      </Button>
                      <Button variant="soft" class="grow" disabled={busyUserAction()} onClick={() => applyBalance(-1)}>
                        − Списать
                      </Button>
                    </div>
                  </div>

                  <div class="card card-tight">
                    <div class="small" style={{ 'font-weight': 700 }}>Выдать предмет</div>
                    <select
                      class="input mt8"
                      value={giveItemId()}
                      onChange={(e) => setGiveItemId(e.currentTarget.value)}
                    >
                      <For each={catalog()}>
                        {(it) => <option value={it.id}>{it.name} ({it.rarity})</option>}
                      </For>
                    </select>
                    <Button variant="soft" block class="mt8" disabled={busyUserAction() || !giveItemId()} onClick={giveItemNow}>
                      Выдать в инвентарь
                    </Button>
                  </div>

                  <div class="card card-tight">
                    <div class="small" style={{ 'font-weight': 700 }}>Модерация</div>
                    <Show when={!u().is_banned}>
                      <input
                        class="input mt8"
                        placeholder="Причина бана"
                        value={banReason()}
                        onInput={(e) => setBanReason(e.currentTarget.value)}
                      />
                    </Show>
                    <Button
                      variant={u().is_banned ? 'primary' : 'soft'}
                      block
                      class="mt8"
                      disabled={busyUserAction()}
                      onClick={toggleBanNow}
                    >
                      {u().is_banned ? 'Разблокировать игрока' : 'Заблокировать игрока'}
                    </Button>
                  </div>
                </div>
              )}
            </Show>
          </Sheet>
        </Show>

        {/* 3. ПРОМОКОДЫ */}
        <Show when={tab() === 'promos'}>
          <Card hero class="mb12">
            <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>Создать промокод</div>
            <div class="flex g8 mt10">
              <input
                class="input grow"
                placeholder="Код (напр. LAUNCH500)"
                value={pCode()}
                onInput={(e) => setPCode(e.currentTarget.value.toUpperCase())}
              />
              <Button variant="soft" onClick={() => setPCode(randomPromoCode())}>Сгенерировать</Button>
            </div>

            <div class="chips no-sb mt10">
              <button class="chip" classList={{ on: pType() === 'cr' }} onClick={() => setPType('cr')}>
                <IconCoins size={14} /> Валюта CR
              </button>
              <button class="chip" classList={{ on: pType() === 'stars_discount' }} onClick={() => setPType('stars_discount')}>
                ⭐ Скидка на донат Stars
              </button>
            </div>

            <div class="flex g8 mt10">
              <Show
                when={pType() === 'cr'}
                fallback={
                  <input
                    class="input grow"
                    type="number"
                    placeholder="Скидка % (1-90)"
                    value={pPct()}
                    onInput={(e) => setPPct(e.currentTarget.value)}
                  />
                }
              >
                <input
                  class="input grow"
                  type="number"
                  placeholder="Сумма CR"
                  value={pAmount()}
                  onInput={(e) => setPAmount(e.currentTarget.value)}
                />
              </Show>
              <input
                class="input grow"
                type="number"
                placeholder="Лимит (0=∞)"
                value={pMaxUses()}
                onInput={(e) => setPMaxUses(e.currentTarget.value)}
              />
              <input
                class="input grow"
                type="number"
                placeholder="Срок (ч)"
                value={pTtlHours()}
                onInput={(e) => setPTtlHours(e.currentTarget.value)}
              />
            </div>

            <label class="flex g8 mt10 small muted" style={{ cursor: 'pointer' }}>
              <input type="checkbox" checked={pSub()} onChange={(e) => setPSub(e.currentTarget.checked)} />
              Требовать подписку на Telegram-канал
            </label>
            <label class="flex g8 mt8 small muted" style={{ cursor: 'pointer' }}>
              <input type="checkbox" checked={pPublish()} onChange={(e) => setPPublish(e.currentTarget.checked)} />
              Сразу опубликовать в канал от лица бота
            </label>

            <Button variant="primary" block class="mt12" disabled={creatingPromo()} onClick={createPromoNow}>
              {creatingPromo() ? 'Создаём…' : 'Создать промокод'}
            </Button>

            <Show when={lastPromoPost()}>
              <div class="card card-tight mt12">
                <div class="small dim mb6">Готовый пост для канала:</div>
                <div class="small" style={{ 'white-space': 'pre-wrap', 'line-height': 1.45 }}>{lastPromoPost()}</div>
                <Button variant="soft" size="sm" class="mt8" onClick={() => copyText(lastPromoPost()!)}>
                  Скопировать текст поста
                </Button>
              </div>
            </Show>
          </Card>

          <Card class="card-tight">
            <Show when={promos().length > 0} fallback={<div class="small dim center">Промокодов пока нет</div>}>
              <For each={promos()}>
                {(p) => (
                  <div class="row">
                    <div class="grow" style={{ 'min-width': 0 }}>
                      <div class="flex g8">
                        <span style={{ 'font-weight': 700, 'font-size': '13.5px' }}>{p.code}</span>
                        <span class="chip-tag" style={{ '--rc': p.is_active ? 'var(--green)' : 'var(--tx-3)' }}>
                          {p.is_active ? 'активен' : 'выкл'}
                        </span>
                      </div>
                      <div class="small dim">
                        {p.reward_type === 'cr' ? `+${fmt(p.amount_cr)} CR` : `-${p.discount_pct}% на ⭐`}
                        {' · '}
                        {p.uses_count}/{p.max_uses === 0 ? '∞' : p.max_uses} исп.
                        {p.expires_at ? ` · до ${timeLeft(p.expires_at)}` : ''}
                      </div>
                    </div>
                    <div class="flex g6" style={{ flex: 'none' }}>
                      <Show when={p.is_active}>
                        <Button
                          variant="soft"
                          size="sm"
                          onClick={() =>
                            adminPublishPromo(p.id)
                              .then(() => toast('Опубликовано в канал!', 'ok'))
                              .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка публикации', 'err'))
                          }
                        >
                          В канал
                        </Button>
                      </Show>
                      <Button variant="soft" size="sm" onClick={() => togglePromoNow(p.id)}>
                        {p.is_active ? 'Выкл' : 'Вкл'}
                      </Button>
                    </div>
                  </div>
                )}
              </For>
            </Show>
          </Card>
        </Show>

        {/* 4. РОЗЫГРЫШИ */}
        <Show when={tab() === 'giveaways'}>
          <Card hero class="mb12">
            <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>Запустить розыгрыш</div>
            <input
              class="input mt10"
              placeholder="Название (напр. Розыгрыш к открытию канала)"
              value={gTitle()}
              onInput={(e) => setGTitle(e.currentTarget.value)}
            />
            <textarea
              class="input input-area mt8"
              placeholder="Описание условий (необязательно)"
              value={gDesc()}
              onInput={(e) => setGDesc(e.currentTarget.value)}
            />

            <div class="chips no-sb mt10">
              <button class="chip" classList={{ on: gPrizeType() === 'cr' }} onClick={() => setGPrizeType('cr')}>CR</button>
              <button class="chip" classList={{ on: gPrizeType() === 'item' }} onClick={() => setGPrizeType('item')}>Предмет</button>
              <button class="chip" classList={{ on: gPrizeType() === 'premium_month' }} onClick={() => setGPrizeType('premium_month')}>Premium 30д</button>
            </div>

            <Show when={gPrizeType() === 'cr'}>
              <input
                class="input mt8"
                type="number"
                placeholder="Приз каждому победителю (CR)"
                value={gPrizeCr()}
                onInput={(e) => setGPrizeCr(e.currentTarget.value)}
              />
            </Show>
            <Show when={gPrizeType() === 'item'}>
              <select
                class="input mt8"
                value={gPrizeItemId()}
                onChange={(e) => setGPrizeItemId(e.currentTarget.value)}
              >
                <For each={catalog()}>
                  {(it) => <option value={it.id}>{it.name} ({it.rarity})</option>}
                </For>
              </select>
            </Show>

            <div class="flex g8 mt8">
              <input
                class="input grow"
                type="number"
                placeholder="Победителей"
                value={gWinners()}
                onInput={(e) => setGWinners(e.currentTarget.value)}
              />
              <input
                class="input grow"
                type="number"
                placeholder="Длительность (ч)"
                value={gHours()}
                onInput={(e) => setGHours(e.currentTarget.value)}
              />
            </div>

            <label class="flex g8 mt10 small muted" style={{ cursor: 'pointer' }}>
              <input type="checkbox" checked={gSub()} onChange={(e) => setGSub(e.currentTarget.checked)} />
              Требовать подписку на Telegram-канал
            </label>
            <label class="flex g8 mt8 small muted" style={{ cursor: 'pointer' }}>
              <input type="checkbox" checked={gPublish()} onChange={(e) => setGPublish(e.currentTarget.checked)} />
              Сразу опубликовать в канал от лица бота
            </label>

            <Button variant="primary" block class="mt12" disabled={creatingGw()} onClick={createGiveawayNow}>
              {creatingGw() ? 'Создаём…' : 'Создать розыгрыш'}
            </Button>

            <Show when={lastGwPost()}>
              <div class="card card-tight mt12">
                <div class="small dim mb6">Готовый пост со ссылкой для канала:</div>
                <div class="small" style={{ 'white-space': 'pre-wrap', 'line-height': 1.45 }}>{lastGwPost()}</div>
                <Button variant="soft" size="sm" class="mt8" onClick={() => copyText(lastGwPost()!)}>
                  Скопировать текст поста
                </Button>
              </div>
            </Show>
          </Card>

          <div style={{ display: 'grid', gap: '10px' }}>
            <For each={giveaways()}>
              {(g) => (
                <Card tight>
                  <div class="flex between g8">
                    <div style={{ 'font-weight': 700, 'font-size': '14px' }}>{g.title}</div>
                    <span class="chip-tag" style={{ '--rc': g.status === 'active' ? 'var(--gold)' : 'var(--tx-3)' }}>
                      {g.status === 'active' ? 'активен' : g.status === 'finished' ? 'завершён' : 'отменён'}
                    </span>
                  </div>
                  <div class="small dim mt4">
                    Участников: {g.participants_count} · Победителей: {g.winners_count}
                    {g.status === 'active' ? ` · осталось ${timeLeft(g.ends_at)}` : ''}
                  </div>
                  <Show when={g.winners.length > 0}>
                    <div class="small mt6" style={{ color: 'var(--green)' }}>
                      Победители: {g.winners.join(', ')}
                    </div>
                  </Show>
                  <Show when={g.status === 'active'}>
                    <div class="flex g8 mt10">
                      <Button variant="primary" size="sm" class="grow" onClick={() => finishGwNow(g.id)}>
                        Подвести итоги
                      </Button>
                      <Button
                        variant="soft"
                        size="sm"
                        onClick={() =>
                          adminPublishGiveaway(g.id)
                            .then(() => toast('Розыгрыш опубликован в канал!', 'ok'))
                            .catch((e) => toast(e instanceof Error ? e.message : 'Ошибка публикации', 'err'))
                        }
                      >
                        В канал
                      </Button>
                      <Button variant="soft" size="sm" onClick={() => cancelGwNow(g.id)}>
                        Отменить
                      </Button>
                    </div>
                  </Show>
                </Card>
              )}
            </For>
          </div>
        </Show>

        {/* 5. РАССЫЛКА */}
        <Show when={tab() === 'broadcast'}>
          <Card hero>
            <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>Рассылка от лица бота</div>
            <div class="small dim mt4" style={{ 'line-height': 1.45 }}>
              Бот @mercanteebot отправит сообщение в ЛС всем незабаненным игрокам. Сначала проверь через «Тест себе».
            </div>
            <textarea
              class="input input-area mt10"
              placeholder="Текст рассылки (до 3500 символов)…"
              maxlength={3500}
              value={bcText()}
              onInput={(e) => {
                setBcText(e.currentTarget.value);
                setBcConfirm(false);
              }}
            />
            <label class="flex g8 mt10 small muted" style={{ cursor: 'pointer' }}>
              <input type="checkbox" checked={bcBtn()} onChange={(e) => setBcBtn(e.currentTarget.checked)} />
              Добавить кнопку «Открыть MERCANT»
            </label>

            <div class="flex g8 mt12">
              <Button
                variant="soft"
                class="grow"
                disabled={bcBusy() || !bcText().trim()}
                onClick={async () => {
                  setBcBusy(true);
                  try {
                    const r = await adminBroadcast({ text: bcText().trim(), include_app_button: bcBtn(), test_only: true });
                    setBcResult(r);
                    toast('Тест отправлен тебе в ЛС бота!', 'ok');
                  } catch (e) {
                    toast(e instanceof Error ? e.message : 'Ошибка теста', 'err');
                  }
                  setBcBusy(false);
                }}
              >
                Тест себе
              </Button>
              <Show
                when={bcConfirm()}
                fallback={
                  <Button
                    variant="primary"
                    class="grow"
                    disabled={bcBusy() || !bcText().trim()}
                    onClick={() => setBcConfirm(true)}
                  >
                    Отправить всем
                  </Button>
                }
              >
                <Button
                  variant="primary"
                  class="grow"
                  disabled={bcBusy()}
                  onClick={async () => {
                    setBcBusy(true);
                    try {
                      const r = await adminBroadcast({ text: bcText().trim(), include_app_button: bcBtn(), test_only: false });
                      setBcResult(r);
                      setBcConfirm(false);
                      toast(`Рассылка завершена: ${r.sent} из ${r.total}`, 'ok');
                    } catch (e) {
                      toast(e instanceof Error ? e.message : 'Ошибка рассылки', 'err');
                    }
                    setBcBusy(false);
                  }}
                >
                  {bcBusy() ? 'Отправка…' : 'Точно всем!'}
                </Button>
              </Show>
            </div>

            <Show when={bcResult()}>
              {(r) => (
                <div class="small muted mt10">
                  {r().test_only ? 'Тест: ' : 'Рассылка: '}
                  доставлено <b style={{ color: 'var(--green)' }}>{r().sent}</b> из {r().total}, ошибок: {r().failed}
                </div>
              )}
            </Show>
          </Card>
        </Show>

        {/* 6. ЛОГИ ОШИБОК */}
        <Show when={tab() === 'logs'}>
          <div class="flex between g8 mb10">
            <div class="chips no-sb grow">
              <button class="chip" classList={{ on: logsFilter() === 'all' }} onClick={() => { setLogsFilter('all'); loadLogs('all'); }}>Все</button>
              <button class="chip" classList={{ on: logsFilter() === 'radar' }} onClick={() => { setLogsFilter('radar'); loadLogs('radar'); }}>Радар</button>
              <button class="chip" classList={{ on: logsFilter() === '500' }} onClick={() => { setLogsFilter('500'); loadLogs('500'); }}>500</button>
              <button class="chip" classList={{ on: logsFilter() === 'frontend' }} onClick={() => { setLogsFilter('frontend'); loadLogs('frontend'); }}>Frontend</button>
              <button class="chip" classList={{ on: logsFilter() === 'bot' }} onClick={() => { setLogsFilter('bot'); loadLogs('bot'); }}>Бот</button>
            </div>
            <Button variant="soft" size="sm" disabled={loadingLogs()} onClick={() => loadLogs()}>Обн.</Button>
            <Button
              variant="soft"
              size="sm"
              onClick={() =>
                adminClearLogs()
                  .then((r) => {
                    toast(`Удалено записей: ${r.deleted}`);
                    loadLogs();
                  })
                  .catch(() => {})
              }
            >
              Очист.
            </Button>
          </div>

          <Show
            when={logs().length > 0}
            fallback={<EmptyState icon={<IconCheck size={26} />} title="Ошибок нет" note="Журнал ошибок пока пуст." />}
          >
            <div style={{ display: 'grid', gap: '8px' }}>
              <For each={logs()}>
                {(l) => {
                  const color = () =>
                    (l.status_code ?? 0) >= 500 || l.level === 'error'
                      ? 'var(--red)'
                      : l.source === 'frontend'
                        ? 'var(--purple)'
                        : 'var(--gold)';
                  return (
                    <Card tight>
                      <div class="flex between g8">
                        <span class="chip-tag" style={{ '--rc': color() }}>
                          {l.status_code ? `${l.source} ${l.status_code}` : l.source}
                        </span>
                        <span class="small dim">{timeAgo(l.created_at)}</span>
                      </div>
                      <Show when={l.endpoint}>
                        <div class="small dim mt6 ellip">{l.endpoint}</div>
                      </Show>
                      <div class="small mt4" style={{ 'font-weight': 600, 'word-break': 'break-word' }}>{l.message}</div>
                      <Show when={l.details}>
                        <div class="small dim mt4" style={{ 'word-break': 'break-word', 'white-space': 'pre-wrap' }}>{l.details}</div>
                      </Show>
                    </Card>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>

        {/* 7. БАГИ */}
        <Show when={tab() === 'bugs'}>
          <Show
            when={bugs().length > 0}
            fallback={<EmptyState icon={<IconCheck size={26} />} title="Новых багов нет" note="Все отчёты игроков уже разобраны." />}
          >
            <div style={{ display: 'grid', gap: '10px' }}>
              <For each={bugs()}>
                {(b) => (
                  <Card tight>
                    <div class="flex between g8">
                      <span style={{ 'font-weight': 700, 'font-size': '13.5px' }}>
                        {b.username ? `@${b.username}` : `ID ${b.telegram_id}`}
                      </span>
                      <span class="small dim">{b.status}</span>
                    </div>
                    <div class="small mt8" style={{ 'line-height': 1.45, 'white-space': 'pre-wrap' }}>{b.description}</div>
                    <div class="flex g8 mt10">
                      <input
                        class="input grow"
                        type="number"
                        placeholder="Награда CR (по ум. 500)"
                        value={rewardInputs()[b.id] ?? '500'}
                        onInput={(e) => setRewardInputs({ ...rewardInputs(), [b.id]: e.currentTarget.value })}
                      />
                      <Button
                        variant="primary"
                        size="sm"
                        icon={<IconCheck size={14} />}
                        disabled={busyBugId() === b.id}
                        onClick={() => rewardBugNow(b.id)}
                      >
                        Наградить
                      </Button>
                      <Button
                        variant="soft"
                        size="sm"
                        icon={<IconClose size={14} />}
                        disabled={busyBugId() === b.id}
                        onClick={() => rejectBugNow(b.id)}
                      >
                        Откл.
                      </Button>
                    </div>
                  </Card>
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Show>
    </div>
  );
}
