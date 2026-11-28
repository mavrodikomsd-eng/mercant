import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, ProgressBar, Sheet } from '../components';
import { ItemGlyph } from '../components/ItemGlyph';
import {
  getChannelInfo,
  getInventory,
  getLeaderboard,
  getOwnShowcase,
  getReferralStats,
  searchPlayers,
  setShowcase,
  type ChannelInfo,
  type InventoryItem,
  type LeaderboardEntryResponse,
  type PlayerSearchEntry,
  type ReferralStats,
} from '../lib/api';
import { toast } from '../stores/toast';
import { useAuthStore } from '../stores/auth';
import { useUserStore } from '../stores/user';
import { go } from '../lib/nav';
import { fmt, fmtHours, initials } from '../lib/format';
import { rarityLabel } from '../lib/rarity';
import {
  IconChevronRight,
  IconCrown,
  IconAlert,
  IconDice,
  IconFactory,
  IconGem,
  IconLogout,
  IconSearch,
  IconSliders,
  IconSparkle,
  IconStore,
  IconSwap,
  IconTarget,
  IconTrophy,
  IconCoins,
  IconUsers,
  type IconProps,
} from '../lib/icons';
import type { JSX } from 'solid-js';

const MENU: { label: string; path: string; icon: (p: IconProps) => JSX.Element }[] = [
  { label: 'Обратная связь', path: '/feedback', icon: IconAlert },
  { label: 'История операций', path: '/transactions', icon: IconCoins },
  { label: 'Обмены', path: '/trades', icon: IconSwap },
  { label: 'Предприятия', path: '/businesses', icon: IconFactory },
  { label: 'Кейсы', path: '/cases', icon: IconSparkle },
  { label: 'Контракты', path: '/contracts', icon: IconTarget },
  { label: 'Кланы', path: '/clans', icon: IconCrown },
  { label: 'Мини-игры', path: '/games', icon: IconDice },
  { label: 'Каталог предметов', path: '/catalog', icon: IconStore },
  { label: 'Казино', path: '/casino', icon: IconDice },
  { label: 'NPC-магазин', path: '/npc-shop', icon: IconStore },
  { label: 'Скупщик', path: '/npc-sell', icon: IconCoins },
  { label: 'Задания', path: '/quests', icon: IconTarget },
  { label: 'Достижения', path: '/achievements', icon: IconTrophy },
  { label: 'События', path: '/events', icon: IconSparkle },
  { label: 'Premium', path: '/premium', icon: IconGem },
  { label: 'О проекте и стек', path: '/tech', icon: IconSparkle },
  { label: 'Настройки', path: '/settings', icon: IconSliders },
];

export default function Profile() {
  const user = useUserStore().user;
  const { logout } = useAuthStore();
  const [board, setBoard] = createSignal<LeaderboardEntryResponse[] | null>(null);
  const [name, setName] = createSignal('');
  const [refStats, setRefStats] = createSignal<ReferralStats | null>(null);
  const [showcaseItems, setShowcaseItems] = createSignal<{ name: string; rarity: string }[]>([]);
  const [pickerOpen, setPickerOpen] = createSignal(false);
  const [inv, setInv] = createSignal<InventoryItem[] | null>(null);
  const [busyShowcase, setBusyShowcase] = createSignal(false);
  const [channel, setChannel] = createSignal<ChannelInfo | null>(null);
  const [searchQ, setSearchQ] = createSignal('');
  const [foundPlayers, setFoundPlayers] = createSignal<PlayerSearchEntry[] | null>(null);
  const [searchingPlayers, setSearchingPlayers] = createSignal(false);

  const runSearch = async () => {
    setSearchingPlayers(true);
    try {
      setFoundPlayers(await searchPlayers(searchQ().trim()));
    } catch {
      setFoundPlayers([]);
    }
    setSearchingPlayers(false);
  };

  const openTgLink = (url: string) => {
    const wa = (window as unknown as { Telegram?: { WebApp?: { openTelegramLink?: (u: string) => void } } })
      .Telegram?.WebApp;
    if (wa?.openTelegramLink) wa.openTelegramLink(url);
    else window.open(url, '_blank');
  };

  onMount(() => {
    setName(user().username ?? user().first_name ?? 'Игрок');
    getReferralStats(user().id).then(setRefStats).catch(() => {});
    getLeaderboard()
      .then(setBoard)
      .catch(() => setBoard([]));
    getOwnShowcase()
      .then((r) => setShowcaseItems(r.showcase_items ?? (r.showcase ? [r.showcase] : [])))
      .catch(() => {});
    getChannelInfo().then(setChannel).catch(() => {});
  });

  const openPicker = () => {
    setInv(null);
    setPickerOpen(true);
    getInventory(user().id).then(setInv).catch(() => setInv([]));
  };

  const pickShowcase = async (instanceId: string) => {
    if (busyShowcase()) return;
    setBusyShowcase(true);
    try {
      await setShowcase(instanceId, 'add');
      const r = await getOwnShowcase();
      setShowcaseItems(r.showcase_items ?? (r.showcase ? [r.showcase] : []));
      setPickerOpen(false);
      toast('Предмет добавлен на витрину', 'ok');
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не получилось выставить', 'err');
    }
    setBusyShowcase(false);
  };

  const clearShowcase = async () => {
    if (busyShowcase()) return;
    setBusyShowcase(true);
    try {
      await setShowcase(null);
      setShowcaseItems([]);
      toast('Витрина очищена');
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не получилось убрать', 'err');
    }
    setBusyShowcase(false);
  };

  const xpPct = () => Math.min(100, Math.round((user().xp / Math.max(1, user().xp_to_next)) * 100));
  const myName = () => user().username ?? '';

  return (
    <div class="page">
      {/* Карточка игрока */}
      <Card hero class="pop">
        <div class="flex g12">
          <div class="avatar" style={{ width: '52px', height: '52px', 'font-size': '18px' }}>
            {initials(name())}
          </div>
          <div class="grow" style={{ 'min-width': 0 }}>
            <div style={{ 'font-weight': 700, 'font-size': '16px' }} class="ellip">
              {name()}
              <Show when={user().is_premium}>
                <span class="chip-tag" style={{ '--rc': 'var(--gold)', 'margin-left': '8px', 'vertical-align': 'middle' }}>Premium</span>
              </Show>
            </div>
            <div class="small dim">
              Уровень {user().level} · {fmt(user().xp)} / {fmt(user().xp_to_next)} XP
            </div>
          </div>
        </div>
        <div class="mt12">
          <ProgressBar value={xpPct()} large />
        </div>
        <div class="flex g16 mt12">
          <div class="stat">
            <div class="stat-v">{fmt(user().xp)}</div>
            <div class="stat-l">опыт</div>
          </div>
          <div class="stat">
            <div class="stat-v">{fmt(user().rep)}</div>
            <div class="stat-l">репутация</div>
          </div>
          <div class="stat">
            <div class="stat-v">{board() ? `#${Math.max(1, (board() ?? []).findIndex((l) => l.username === myName()) + 1)}` : '—'}</div>
            <div class="stat-l">место в топе</div>
          </div>
          <div class="stat">
            <div class="stat-v">{fmtHours(user().hours_in_game)}</div>
            <div class="stat-l">в игре</div>
          </div>
        </div>
      </Card>

      {/* Витрина (до 3 предметов) */}
      <div class="sec">
        <h2>Витрина ({showcaseItems().length}/3)</h2>
      </div>
      <Card hero class="card-tight">
        <Show
          when={showcaseItems().length > 0}
          fallback={
            <div class="flex between g10">
              <div class="small muted" style={{ 'line-height': 1.45 }}>
                Выставь до 3 предметов, которыми гордишься — их увидят все в топе коллекционеров.
              </div>
              <Button variant="soft" size="sm" onClick={openPicker}>Поставить</Button>
            </div>
          }
        >
          <div style={{ display: 'grid', gap: '8px' }}>
            <For each={showcaseItems()}>
              {(it) => (
                <div class="flex g10" style={{ 'min-width': 0 }}>
                  <span class="tile-icon" style={{ width: '44px', height: '44px', flex: 'none' }}>
                    <ItemGlyph name={it.name} size={26} />
                  </span>
                  <div class="grow" style={{ 'min-width': 0 }}>
                    <div class="ellip" style={{ 'font-weight': 700, 'font-size': '13.5px' }}>{it.name}</div>
                    <div class="small dim">{rarityLabel(it.rarity)}</div>
                  </div>
                </div>
              )}
            </For>
            <div class="flex g6 mt4">
              <Show when={showcaseItems().length < 3}>
                <Button variant="soft" size="sm" class="grow" onClick={openPicker}>+ Добавить</Button>
              </Show>
              <Button variant="soft" size="sm" class="grow" disabled={busyShowcase()} onClick={clearShowcase}>Очистить</Button>
            </div>
          </div>
        </Show>
      </Card>

      {/* Поиск игроков */}
      <div class="sec">
        <h2>Найти игрока</h2>
      </div>
      <Card class="card-tight mb12">
        <div class="flex g8">
          <input
            class="input grow"
            placeholder="Ник (@username) или ID"
            value={searchQ()}
            onInput={(e) => setSearchQ(e.currentTarget.value)}
            onKeyDown={(e) => e.key === 'Enter' && runSearch()}
          />
          <Button variant="soft" icon={<IconSearch size={15} />} disabled={searchingPlayers()} onClick={runSearch}>
            Найти
          </Button>
        </div>
        <Show when={foundPlayers()}>
          <div class="mt10">
            <Show when={foundPlayers()!.length > 0} fallback={<div class="small dim center">Никого не найдено</div>}>
              <For each={foundPlayers()!}>
                {(pl) => {
                  const key = pl.username || pl.user_id;
                  return (
                    <div class="row" style={{ cursor: 'pointer' }} onClick={() => go(`/player/${encodeURIComponent(key)}`)}>
                      <div class="grow ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>
                        {pl.username ? `@${pl.username}` : pl.first_name ?? 'Игрок'}
                        <Show when={pl.is_premium}>
                          <span class="ico" style={{ color: 'var(--gold)', display: 'inline-grid', 'vertical-align': 'middle', 'margin-left': '4px' }}>
                            <IconCrown size={12} />
                          </span>
                        </Show>
                      </div>
                      <span class="small dim">{pl.level} ур.</span>
                      <span class="num small" style={{ color: 'var(--gold-2)', 'font-weight': 600 }}>{fmt(pl.cr)}</span>
                    </div>
                  );
                }}
              </For>
            </Show>
          </div>
        </Show>
      </Card>

      {/* Лидерборд */}
      <div class="sec">
        <h2>Топ коллекционеров</h2>
      </div>
      <Card class="card-tight">
        <Show
          when={board()}
          fallback={<div class="sk" style={{ height: '150px' }} />}
        >
          <Show when={board()!.length > 0} fallback={<div class="small dim center">Таблица пока пуста</div>}>
            <For each={board()!.slice(0, 6)}>
              {(l, i) => {
                const me = () => l.username === myName();
                return (
                  <div
                    class="row"
                    style={{ cursor: l.username ? 'pointer' : undefined }}
                    onClick={() => l.username && go(`/player/${encodeURIComponent(l.username)}`)}
                  >
                    <span
                      class="lb-place"
                      classList={{ top: i() < 3, me: me() }}
                    >
                      {i() < 3 ? <IconCrown size={14} /> : <span class="num">{i() + 1}</span>}
                    </span>
                    <div class="grow ellip" style={{ 'font-weight': me() ? 700 : 600, 'font-size': '13px' }}>
                      {l.username ?? '—'}
                      <Show when={l.is_premium}>
                        <span class="ico" style={{ color: 'var(--gold)', display: 'inline-grid', 'vertical-align': 'middle', 'margin-left': '4px' }}>
                          <IconCrown size={12} />
                        </span>
                      </Show>
                      <Show when={me()}>
                        <span class="chip-tag" style={{ '--rc': 'var(--gold)', 'margin-left': '7px' }}>вы</span>
                      </Show>
                    </div>
                    <span class="small dim">{l.level} ур. · {fmtHours(l.hours_in_game)}</span>
                    <span class="num small" style={{ color: 'var(--gold-2)', 'font-weight': 600 }}>{fmt(l.cr)}</span>
                  </div>
                );
              }}
            </For>
          </Show>
        </Show>
      </Card>

      {/* Реферальная система */}
      <div class="sec">
        <h2>Пригласи друга</h2>
      </div>
      <Card hero class="card-tight">
        <div class="small muted" style={{ 'line-height': 1.5 }}>
          Друг переходит по твоей ссылке и регистрируется — вы оба получаете CR:
          <span class="num" style={{ color: 'var(--gold-2)', 'font-weight': 700 }}> тебе 2500</span>, ему 500.
        </div>
        <Show when={user().telegram_id > 0} fallback={
          <div class="small dim mt8">Ссылка появится после входа через Telegram на телефоне — открой Mini App там один раз.</div>
        }>
          <div class="flex g8 mt12">
            <div class="input grow ellip" style={{ display: 'flex', 'align-items': 'center' }}>
              t.me/mercanteebot?start=ref_{user().telegram_id}
            </div>
            <Button
              variant="soft"
              onClick={() => {
                const link = `https://t.me/mercanteebot?start=ref_${user().telegram_id}`;
                navigator.clipboard?.writeText(link).then(() => toast('Ссылка скопирована'));
              }}
            >
              Копировать
            </Button>
          </div>
          <Show when={refStats()}>
            <div class="flex g16 mt12">
              <div class="stat">
                <div class="stat-v">{refStats()!.invited}</div>
                <div class="stat-l">приглашено</div>
              </div>
              <div class="stat">
                <div class="stat-v" style={{ color: 'var(--gold-2)' }}>{fmt(refStats()!.earned_cr)}</div>
                <div class="stat-l">CR заработано</div>
              </div>
            </div>
          </Show>
        </Show>
      </Card>

      {/* Разделы */}
      <div class="sec">
        <h2>Разделы</h2>
      </div>
      <Show when={user().is_admin}>
        <Card hero class="card-tight mb12">
          <button class="menu-row" onClick={() => go('/admin')}>
            <span class="ico" style={{ color: 'var(--gold)' }}><IconCrown size={17} /></span>
            <span class="grow" style={{ 'font-weight': 700, 'font-size': '14px', color: 'var(--gold-2)' }}>
              Админ-панель
            </span>
            <span style={{ color: 'var(--gold)', display: 'grid' }}>
              <IconChevronRight size={16} />
            </span>
          </button>
        </Card>
      </Show>
      <Show when={channel()?.channel_link}>
        <Card class="card-tight mb12">
          <button class="menu-row" onClick={() => openTgLink(channel()!.channel_link)}>
            <span class="ico" style={{ color: 'var(--gold)' }}><IconSparkle size={17} /></span>
            <span class="grow" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>
              Канал {channel()!.channel_id || 'MERCANT'}
            </span>
            <span class="small dim" style={{ 'margin-right': '4px' }}>Промо и розыгрыши</span>
            <span style={{ color: 'var(--tx-3)', display: 'grid' }}>
              <IconChevronRight size={16} />
            </span>
          </button>
        </Card>
      </Show>
      <Card hero class="card-tight mb12">
        <button class="menu-row" onClick={() => go('/premium')}>
          <span class="ico" style={{ color: 'var(--gold)' }}><IconGem size={17} /></span>
          <span class="grow" style={{ 'font-weight': 700, 'font-size': '13.5px' }}>
            Поддержать проект ⭐
          </span>
          <span class="small dim" style={{ 'margin-right': '4px' }}>Stars и Premium</span>
          <span style={{ color: 'var(--gold)', display: 'grid' }}>
            <IconChevronRight size={16} />
          </span>
        </button>
      </Card>
      <Card class="card-tight">
        <For each={MENU}>
          {(m) => {
            const MIcon = m.icon;
            return (
              <button class="menu-row" onClick={() => go(m.path)}>
                <span class="ico"><MIcon size={17} /></span>
                <span class="grow" style={{ 'font-weight': 650, 'font-size': '13.5px' }}>{m.label}</span>
                <span style={{ color: 'var(--tx-3)', display: 'grid' }}>
                  <IconChevronRight size={16} />
                </span>
              </button>
            );
          }}
        </For>
      </Card>

      {/* Выбор предмета на витрину */}
      <Sheet open={pickerOpen()} title="Поставить на витрину" onClose={() => setPickerOpen(false)}>
        <div class="small dim mb12">Любой предмет из твоего инвентаря — его увидят другие игроки.</div>
        <Show
          when={inv()}
          fallback={<div class="sk" style={{ height: '160px', 'border-radius': '16px' }} />}
        >
          <Show when={inv()!.length > 0} fallback={<div class="small dim center">Инвентарь пуст</div>}>
            <div style={{ display: 'grid', gap: '8px' }}>
              <For each={inv()!}>
                {(it) => (
                  <div class="row">
                    <span class="tile-icon" style={{ width: '40px', height: '40px', flex: 'none' }}>
                      <ItemGlyph name={it.item_name} size={24} />
                    </span>
                    <div class="grow" style={{ 'min-width': 0 }}>
                      <div class="ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>{it.item_name}</div>
                      <div class="small dim">{rarityLabel(it.item_rarity)}</div>
                    </div>
                    <Button variant="soft" size="sm" disabled={busyShowcase()} onClick={() => pickShowcase(it.id)}>
                      Выбрать
                    </Button>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Sheet>

      <Button
        variant="soft"
        block
        class="mt16"
        icon={<IconLogout size={16} />}
        onClick={logout}
      >
        Выйти из аккаунта
      </Button>
    </div>
  );
}
