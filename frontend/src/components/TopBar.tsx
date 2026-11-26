import { createSignal, For, onMount, Show } from 'solid-js';
import { back, go } from '../lib/nav';
import { IS_MOCK, getNotifications, type Notification } from '../lib/api';
import { useWallet } from '../stores/wallet';
import { useUserStore } from '../stores/user';
import { IconBell, IconChevronLeft, IconCoin, IconLogoMark } from '../lib/icons';
import { timeAgo } from '../lib/format';
import { CountUp } from './CountUp';
import { Sheet } from './Sheet';
import { EmptyState } from './EmptyState';

export function TopBar(props: { title: string; back?: boolean }) {
  const wallet = useWallet();
  const [notifOpen, setNotifOpen] = createSignal(false);
  const [notifs, setNotifs] = createSignal<Notification[]>([]);

  const loadNotifs = () => {
    getNotifications(useUserStore().user().id)
      .then(setNotifs)
      .catch(() => {});
  };

  onMount(() => {
    wallet.refresh();
    loadNotifs();
  });

  const unread = () => notifs().filter((n) => !n.is_read).length;

  const openNotifs = () => {
    loadNotifs();
    setNotifOpen(true);
  };

  return (
    <>
      <header class="topbar">
        <div class="topbar-title">
          <Show
            when={props.back}
            fallback={<IconLogoMark size={24} />}
          >
            <button
              class="icon-btn"
              style={{ width: '30px', height: '30px', background: 'transparent', border: 'none' }}
              onClick={back}
              aria-label="Назад"
            >
              <IconChevronLeft size={19} />
            </button>
          </Show>
          <span class="ellip">{props.title}</span>
        </div>
        <div class="topbar-side">
          <Show when={IS_MOCK}>
            <span class="chip-demo">демо</span>
          </Show>
          <button class="pill-balance" onClick={() => go('/')} aria-label="Баланс">
            <span style={{ color: 'var(--gold)', display: 'grid' }}>
              <IconCoin size={16} />
            </span>
            <CountUp value={wallet.balance()} />
          </button>
          <button class="icon-btn" aria-label="Уведомления" onClick={openNotifs}>
            <IconBell size={17} />
            <Show when={unread() > 0}>
              <span class="badge-dot" />
            </Show>
          </button>
        </div>
      </header>

      <Sheet open={notifOpen()} title="Уведомления" onClose={() => setNotifOpen(false)}>
        <Show
          when={notifs().length > 0}
          fallback={<EmptyState icon={<IconBell size={24} />} title="Пока пусто" note="Уведомления о сделках, обменах и событиях появятся здесь." />}
        >
          <For each={notifs()}>
            {(n) => (
              <div class="row">
                <div class="ico" style={{ color: n.is_read ? 'var(--tx-3)' : 'var(--gold)' }}>
                  <IconBell size={17} />
                </div>
                <div class="grow">
                  <div class="flex between g8">
                    <div style={{ 'font-weight': 700, 'font-size': '13.5px' }} class="ellip">{n.title}</div>
                    <span class="small dim nowrap">{timeAgo(n.created_at)}</span>
                  </div>
                  <div class="small muted" style={{ 'line-height': 1.45 }}>{n.message}</div>
                </div>
              </div>
            )}
          </For>
        </Show>
      </Sheet>
    </>
  );
}
