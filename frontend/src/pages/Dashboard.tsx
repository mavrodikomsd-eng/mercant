import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, DropReveal, Section, Sheet, Ring, ProgressBar } from '../components';
import { CountUp } from '../components';
import { go } from '../lib/nav';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import {
  claimCollectionReward,
  claimDaily,
  claimStreak,
  getChannelInfo,
  getCollectionsWithProgress,
  getDailyStatus,
  getNotifications,
  getStreakStatus,
  redeemPromo,
  transferCr,
  type ChannelInfo,
  type CollectionWithProgress,
  type Notification,
  type StreakStatus,
} from '../lib/api';
import { fmt, fmtSigned, timeAgo, timeLeft } from '../lib/format';
import { rarityClass } from '../lib/rarity';
import {
  IconArrowDownLeft,
  IconArrowUpRight,
  IconBag,
  IconBell,
  IconBox,
  IconCoins,
  IconCrown,
  IconDice,
  IconFactory,
  IconGem,
  IconInfo,
  IconSparkle,
  IconStore,
  IconSwap,
  IconTag,
  IconTarget,
  IconTrendUp,
  IconTrophy,
  type IconProps,
} from '../lib/icons';
import type { JSX } from 'solid-js';

const NOTIF_ICONS: Record<string, (p: IconProps) => JSX.Element> = {
  purchase: IconTag,
  trade: IconSwap,
  event: IconSparkle,
  achievement: IconTrophy,
  feedback: IconInfo,
};

const BOT_USERNAME = 'mercanteebot';

/** Открыть Telegram-ссылку через WebApp API или в новой вкладке. */
function openTgLink(url: string) {
  const wa = (window as unknown as { Telegram?: { WebApp?: { openTelegramLink?: (u: string) => void } } })
    .Telegram?.WebApp;
  if (wa?.openTelegramLink) {
    wa.openTelegramLink(url);
  } else {
    window.open(url, '_blank');
  }
}

/** Пополнение через бота: deep-link открывает чат с меню пакетов звёзд. */
function openBotTopup() {
  openTgLink(`https://t.me/${BOT_USERNAME}?start=topup`);
}

export default function Dashboard() {
  const wallet = useWallet();
  const { user } = useUserStore();
  const [notifs, setNotifs] = createSignal<Notification[] | null>(null);
  const [cols, setCols] = createSignal<CollectionWithProgress[] | null>(null);
  const [transferOpen, setTransferOpen] = createSignal(false);
  const [toUser, setToUser] = createSignal('');
  const [amount, setAmount] = createSignal('');
  const [sending, setSending] = createSignal(false);
  const [dailyReady, setDailyReady] = createSignal<boolean | null>(null);
  const [dailyNext, setDailyNext] = createSignal<string | null>(null);
  const [busyDaily, setBusyDaily] = createSignal(false);
  const [dailyWon, setDailyWon] = createSignal<{ item_name: string; rarity: string } | null>(null);
  const [streak, setStreak] = createSignal<StreakStatus | null>(null);
  const [busyStreak, setBusyStreak] = createSignal(false);
  const [promoOpen, setPromoOpen] = createSignal(false);
  const [promoCode, setPromoCode] = createSignal('');
  const [busyPromo, setBusyPromo] = createSignal(false);
  const [channel, setChannel] = createSignal<ChannelInfo | null>(null);

  const refreshStreak = () => {
    getStreakStatus().then(setStreak).catch(() => setStreak(null));
  };

  const claimStreakNow = async () => {
    if (busyStreak()) return;
    setBusyStreak(true);
    try {
      const r = await claimStreak();
      toast(`День ${r.streak} стрика: +${fmt(r.reward_cr)} CR`, 'ok');
      refreshStreak();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Стрик не засчитался', 'err');
    }
    setBusyStreak(false);
  };

  onMount(() => {
    wallet.refresh();
    getNotifications(user().id).then(setNotifs).catch(() => setNotifs([]));
    getCollectionsWithProgress(user().id).then(setCols).catch(() => setCols([]));
    refreshDaily();
    refreshStreak();
    getChannelInfo().then(setChannel).catch(() => {});
  });

  const refreshDaily = () => {
    getDailyStatus(user().id)
      .then((s) => {
        setDailyReady(s.available);
        setDailyNext(s.next_claim_at);
      })
      .catch(() => setDailyReady(false));
  };

  const claimDailyNow = async () => {
    if (busyDaily()) return;
    setBusyDaily(true);
    try {
      const r = await claimDaily(user().id);
      setDailyWon({ item_name: r.item_name, rarity: r.rarity });
      setDailyReady(false);
      setDailyNext(r.next_claim_at);
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Дроп не получился', 'err');
    }
    setBusyDaily(false);
  };

  const dailyLeft = () => {
    const next = dailyNext();
    if (!next) return '';
    return `через ${timeLeft(next)}`;
  };

  const xpPct = () => Math.min(100, Math.round((user().xp / Math.max(1, user().xp_to_next)) * 100));

  const submitTransfer = async () => {
    const to = toUser().trim();
    const amt = parseInt(amount(), 10);
    if (!to) return toast('Укажите имя получателя', 'err');
    if (!Number.isFinite(amt) || amt <= 0) return toast('Введите сумму перевода', 'err');
    if (amt > wallet.balance()) return toast('Недостаточно CR на балансе', 'err');
    setSending(true);
    try {
      await transferCr({ from_user_id: user().id, to_user_id: to, amount: amt, description: 'Перевод через Mini App' });
      toast(`${fmt(amt)} CR отправлены игроку ${to}`);
      setTransferOpen(false);
      setToUser('');
      setAmount('');
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Перевод не удался', 'err');
    }
    setSending(false);
  };

  const claim = async (id: string) => {
    try {
      const reward = await claimCollectionReward(id, user().id);
      toast(`Награда: ${fmt(reward.cr)} CR${reward.special ? ` и ${reward.special}` : ''}`);
      getCollectionsWithProgress(user().id).then(setCols).catch(() => {});
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось получить награду', 'err');
    }
  };

  return (
    <div class="page">
      {/* Баланс */}
      <Card hero class="pop">
        <div class="flex between">
          <span class="stat-l">Баланс</span>
          <Show when={wallet.delta7d() !== 0}>
            <span class="delta-chip" classList={{ down: wallet.delta7d() < 0 }}>
              <IconTrendUp size={13} />
              {fmtSigned(wallet.delta7d())} CR за неделю
            </span>
          </Show>
        </div>
        <div class="flex g10" style={{ 'margin-top': '10px' }}>
          <CountUp value={wallet.balance()} class="num gold-grad shine" />
          <span class="gold-grad" style={{ 'font-family': 'var(--font-d)', 'font-size': '17px', 'font-weight': 600, 'padding-top': '10px' }}>
            CR
          </span>
        </div>
        <div class="flex g8 mt16">
          <Button
            variant="primary"
            class="grow"
            icon={<IconArrowDownLeft size={16} />}
            onClick={() => openBotTopup()}
          >
            Пополнить
          </Button>
          <Button variant="soft" class="grow" icon={<IconArrowUpRight size={16} />} onClick={() => setTransferOpen(true)}>
            Перевести
          </Button>
        </div>
        <button
          class="small dim mt10"
          style={{ background: 'none', border: 'none', padding: 0, cursor: 'pointer', 'text-decoration': 'underline' }}
          onClick={() => go('/transactions')}
        >
          История операций →
        </button>
      </Card>

      {/* Уровень и репутация */}
      <Card tight class="pop d1 mt12">
        <div class="flex between mb8">
          <div class="flex g8">
            <span class="lvl-badge">{user().level}</span>
            <div>
              <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>Уровень {user().level}</div>
              <div class="small dim">
                {fmt(user().xp)} / {fmt(user().xp_to_next)} XP
              </div>
            </div>
          </div>
          <div class="end">
            <div class="stat-v" style={{ 'font-size': '14px' }}>{fmt(user().rep)}</div>
            <div class="stat-l">репутация</div>
          </div>
        </div>
        <ProgressBar value={xpPct()} large />
      </Card>

      {/* Ежедневный дроп */}
      <Card hero class="pop d1 mt12 flex between g12">
        <div class="flex g10" style={{ 'min-width': 0 }}>
          <span class="ico" style={{ color: 'var(--gold)' }}>
            <IconBox size={18} />
          </span>
          <div style={{ 'min-width': 0 }}>
            <div style={{ 'font-weight': 700, 'font-size': '14px' }}>Ежедневный дроп</div>
            <div class="small dim">
              <Show when={dailyReady() === true} fallback="Дроп забран — следующий через 4 часа">
                Раз в 4 часа — случайный предмет: продай скупщику или оставь себе
              </Show>
            </div>
          </div>
        </div>
        <Show
          when={dailyReady() === true}
          fallback={<span class="small dim nowrap">{dailyLeft()}</span>}
        >
          <Button variant="primary" size="sm" claim disabled={busyDaily()} onClick={claimDailyNow}>
            Забрать
          </Button>
        </Show>
      </Card>

      {/* Стрик входов */}
      <Card hero class="pop d1 mt12 flex between g12">
        <div class="flex g10" style={{ 'min-width': 0 }}>
          <span class="ico" style={{ color: 'var(--gold)' }}>
            <IconTrendUp size={18} />
          </span>
          <div style={{ 'min-width': 0 }}>
            <div style={{ 'font-weight': 700, 'font-size': '14px' }}>
              Стрик входов
              <Show when={streak() && streak()!.streak > 0}>
                <span class="small dim" style={{ 'margin-left': '7px' }}>{streak()!.streak} дн подряд</span>
              </Show>
            </div>
            <div class="small dim">
              <Show when={streak()?.available} fallback="За сегодня уже получено — заходи завтра">
                День {streak()!.today_day} · {fmt(streak()!.reward_cr)} CR за вход
              </Show>
            </div>
          </div>
        </div>
        <Show
          when={streak()?.available === true}
          fallback={<span class="small dim nowrap">до +1000 CR</span>}
        >
          <Button variant="primary" size="sm" claim disabled={busyStreak()} onClick={claimStreakNow}>
            Забрать
          </Button>
        </Show>
      </Card>

      {/* Быстрые действия */}
      <Section title="Быстрые действия">
        <div class="qa-grid">
          <button class="qa" onClick={() => go('/inventory')}>
            <span class="ico"><IconBox size={19} /></span>
            <span class="grow" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>Инвентарь</span>
          </button>
          <button class="qa" onClick={() => go('/market')}>
            <span class="ico"><IconStore size={19} /></span>
            <span class="grow" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>Рынок</span>
          </button>
          <button class="qa" onClick={() => go('/trades')}>
            <span class="ico"><IconSwap size={19} /></span>
            <span class="grow" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>Обмены</span>
          </button>
          <button class="qa" onClick={() => go('/businesses')}>
            <span class="ico"><IconFactory size={19} /></span>
            <span class="grow" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>Предприятия</span>
          </button>
        </div>
      </Section>

      {/* Сервисы */}
      <div class="chips no-sb mt16">
        <button class="chip" onClick={() => setPromoOpen(true)}><IconTag size={14} /> Промокод</button>
        <button class="chip" onClick={() => go('/events')}><IconSparkle size={14} /> Розыгрыши</button>
        <button class="chip" onClick={() => go('/npc-shop')}><IconBag size={14} /> NPC-магазин</button>
        <button class="chip" onClick={() => go('/npc-sell')}><IconCoins size={14} /> Скупщик</button>
        <button class="chip" onClick={() => go('/cases')}><IconBox size={14} /> Кейсы</button>
        <button class="chip" onClick={() => go('/contracts')}><IconTarget size={14} /> Контракты</button>
        <button class="chip" onClick={() => go('/clans')}><IconCrown size={14} /> Кланы</button>
        <button class="chip" onClick={() => go('/games')}><IconDice size={14} /> Мини-игры</button>
        <button class="chip" onClick={() => go('/catalog')}><IconBox size={14} /> Каталог</button>
        <button class="chip" onClick={() => go('/casino')}><IconDice size={14} /> Казино</button>
        <button class="chip" onClick={() => go('/quests')}><IconTarget size={14} /> Задания</button>
        <button class="chip" onClick={() => go('/achievements')}><IconTrophy size={14} /> Достижения</button>
        <button class="chip" onClick={() => go('/tech')}><IconSparkle size={14} /> Стек / Инфо</button>
        <button class="chip" onClick={() => go('/premium')}><IconGem size={14} /> Premium</button>
      </div>

      {/* Telegram-канал проекта */}
      <Show when={channel()?.channel_link}>
        <Card
          tight
          class="pop d1 mt12 flex between g10"
          onClick={() => openTgLink(channel()!.channel_link)}
        >
          <div class="flex g10" style={{ 'min-width': 0 }}>
            <span class="ico" style={{ color: 'var(--gold)' }}><IconSparkle size={18} /></span>
            <div style={{ 'min-width': 0 }}>
              <div class="ellip" style={{ 'font-weight': 700, 'font-size': '13.5px' }}>
                Канал {channel()!.channel_id || 'MERCANT'}
              </div>
              <div class="small dim ellip">Промокоды на CR и ⭐, розыгрыши и новости</div>
            </div>
          </div>
          <Button variant="soft" size="sm">Открыть</Button>
        </Card>
      </Show>

      {/* Коллекции */}
      <Section title="Коллекции" link="Все" onLink={() => go('/collections')}>
        <Show
          when={cols()}
          fallback={<div class="sk" style={{ height: '104px', 'border-radius': '16px' }} />}
        >
          <div class="hscroll no-sb">
            <For each={cols()!.slice(0, 6)}>
              {(c) => {
                const pct = () => (c.items_total > 0 ? Math.round((c.items_collected / c.items_total) * 100) : 0);
                return (
                  <button
                    class={`coll-mini ${rarityClass('')}`}
                    classList={{ ready: c.is_completed && !c.reward_claimed }}
                    onClick={() => (c.is_completed && !c.reward_claimed ? claim(c.id) : go('/collections'))}
                  >
                    <div style={{ position: 'relative', display: 'grid', 'place-items': 'center' }}>
                      <Ring value={pct()} size={44} stroke={4} class={c.is_completed ? 'r-legendary' : undefined} />
                      <span class="num" style={{ 'font-size': '10.5px', position: 'absolute' }}>{pct()}%</span>
                    </div>
                    <div class="ellip" style={{ 'font-weight': 700, 'font-size': '12px', 'text-align': 'left' }}>{c.name}</div>
                    <div class="small dim" style={{ 'text-align': 'left' }}>
                      {c.is_completed && !c.reward_claimed ? 'Награда готова' : `${c.items_collected} из ${c.items_total}`}
                    </div>
                  </button>
                );
              }}
            </For>
          </div>
        </Show>
      </Section>

      {/* Активность */}
      <Section title="Последние события">
        <Show
          when={notifs()}
          fallback={<div class="sk" style={{ height: '180px', 'border-radius': '16px' }} />}
        >
          <Card class="card-tight">
            <Show
              when={notifs()!.length > 0}
              fallback={
                <div class="small dim center" style={{ padding: '10px' }}>
                  Событий пока нет
                </div>
              }
            >
              <For each={notifs()!.slice(0, 4)}>
                {(n) => {
                  const NIcon = NOTIF_ICONS[n.type] ?? IconBell;
                  return (
                    <div class="row">
                      <span class="ico"><NIcon size={17} /></span>
                      <div class="grow" style={{ 'min-width': 0 }}>
                        <div class="ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>{n.title}</div>
                        <div class="small dim ellip">{n.message}</div>
                      </div>
                      <span class="small dim nowrap">{timeAgo(n.created_at)}</span>
                    </div>
                  );
                }}
              </For>
            </Show>
          </Card>
        </Show>
      </Section>

      {/* Перевод */}
      <Sheet open={transferOpen()} title="Перевести CR" onClose={() => setTransferOpen(false)}>
        <div class="small dim mb12">
          Игрок получит сумму целиком, без комиссии. Укажите имя пользователя в игре.
        </div>
        <label class="label">Получатель</label>
        <input
          class="input"
          placeholder="Например, kira_t"
          value={toUser()}
          onInput={(e) => setToUser(e.currentTarget.value)}
        />
        <label class="label">Сумма, CR</label>
        <input
          class="input"
          inputmode="numeric"
          placeholder={`Доступно ${fmt(wallet.balance())} CR`}
          value={amount()}
          onInput={(e) => setAmount(e.currentTarget.value)}
        />
        <Button variant="primary" block class="mt16" disabled={sending()} onClick={submitTransfer}>
          {sending() ? 'Отправляем…' : 'Перевести'}
        </Button>
      </Sheet>

      {/* Промокод */}
      <Sheet open={promoOpen()} title="Активировать промокод" onClose={() => setPromoOpen(false)}>
        <div class="small dim mb12">
          Введи промокод из Telegram-канала MERCANT — получишь CR или скидку на звёзды.
        </div>
        <input
          class="input"
          placeholder="Например: MERCANT500"
          value={promoCode()}
          onInput={(e) => setPromoCode(e.currentTarget.value.toUpperCase())}
        />
        <Button
          variant="primary"
          block
          class="mt12"
          disabled={busyPromo() || !promoCode().trim()}
          onClick={async () => {
            if (busyPromo()) return;
            setBusyPromo(true);
            try {
              const res = await redeemPromo(promoCode().trim());
              toast(res.message, 'ok');
              setPromoCode('');
              setPromoOpen(false);
              wallet.refresh();
            } catch (e) {
              toast(e instanceof Error ? e.message : 'Не удалось активировать', 'err');
            }
            setBusyPromo(false);
          }}
        >
          {busyPromo() ? 'Проверяем…' : 'Активировать'}
        </Button>
        <Button variant="soft" block class="mt8" onClick={() => { setPromoOpen(false); go('/events'); }}>
          К розыгрышам и каналу
        </Button>
      </Sheet>

      <DropReveal
        open={!!dailyWon()}
        title="Ежедневный дроп!"
        item={dailyWon() ? { name: dailyWon()!.item_name, rarity: dailyWon()!.rarity } : null}
        onClose={() => setDailyWon(null)}
      />
    </div>
  );
}
