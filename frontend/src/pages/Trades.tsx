import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, Sheet } from '../components';
import {
  acceptTrade,
  cancelTrade,
  createTrade,
  getInventory,
  getPlayer,
  getTrades,
  rejectTrade,
  searchPlayers,
  type InventoryItem,
  type PlayerInventoryItem,
  type PlayerSearchEntry,
  type Trade,
} from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt, timeAgo } from '../lib/format';
import { IconCheck, IconClose, IconPlus, IconSearch, IconSwap } from '../lib/icons';

const STATUS_LABEL: Record<string, string> = {
  pending: 'В ожидании',
  accepted: 'Принят',
  rejected: 'Отклонён',
  cancelled: 'Отменён',
  completed: 'Завершён',
};

export default function Trades() {
  const [trades, setTrades] = createSignal<Trade[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [tab, setTab] = createSignal<'in' | 'out'>('in');
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  // Предложение нового обмена
  const [newOpen, setNewOpen] = createSignal(false);
  const [playerQ, setPlayerQ] = createSignal('');
  const [players, setPlayers] = createSignal<PlayerSearchEntry[]>([]);
  const [partner, setPartner] = createSignal<PlayerSearchEntry | null>(null);
  const [partnerInv, setPartnerInv] = createSignal<PlayerInventoryItem[]>([]);
  const [myInv, setMyInv] = createSignal<InventoryItem[]>([]);
  const [mySelected, setMySelected] = createSignal<string[]>([]);
  const [theirSelected, setTheirSelected] = createSignal<string[]>([]);
  const [myCr, setMyCr] = createSignal('');
  const [theirCr, setTheirCr] = createSignal('');
  const [sending, setSending] = createSignal(false);

  const load = () => {
    setError(null);
    setTrades(null);
    getTrades(user().id)
      .then(setTrades)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const openNewTrade = () => {
    setNewOpen(true);
    setPartner(null);
    setPartnerInv([]);
    setMySelected([]);
    setTheirSelected([]);
    setMyCr('');
    setTheirCr('');
    searchPlayers('')
      .then((list) => setPlayers(list.filter((pl) => pl.user_id !== user().id)))
      .catch(() => setPlayers([]));
    getInventory(user().id)
      .then((list) => setMyInv(list.filter((i) => !i.is_listed)))
      .catch(() => setMyInv([]));
  };

  const findPlayers = async () => {
    try {
      const list = await searchPlayers(playerQ().trim());
      setPlayers(list.filter((pl) => pl.user_id !== user().id));
    } catch {
      setPlayers([]);
    }
  };

  const pickPartner = async (pl: PlayerSearchEntry) => {
    setPartner(pl);
    setTheirSelected([]);
    try {
      const prof = await getPlayer(pl.username || pl.user_id);
      setPartnerInv(prof.inventory);
    } catch {
      setPartnerInv([]);
    }
  };

  const toggleId = (list: string[], setList: (v: string[]) => void, id: string) => {
    setList(list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);
  };

  const submitNewTrade = async () => {
    const p = partner();
    if (!p || sending()) return;
    const crInit = Math.max(0, parseInt(myCr(), 10) || 0);
    const crPart = Math.max(0, parseInt(theirCr(), 10) || 0);
    if (crInit === 0 && crPart === 0 && mySelected().length === 0 && theirSelected().length === 0) {
      return toast('Выбери хотя бы один предмет или сумму CR', 'err');
    }
    setSending(true);
    try {
      await createTrade({
        initiator_id: user().id,
        partner_id: p.user_id,
        cr_from_initiator: crInit,
        cr_from_partner: crPart,
        item_instance_ids_from_initiator: mySelected(),
        item_instance_ids_from_partner: theirSelected(),
      });
      toast('Предложение обмена отправлено!', 'ok');
      setNewOpen(false);
      setTab('out');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось создать обмен', 'err');
    }
    setSending(false);
  };

  const incoming = () => (trades() ?? []).filter((t) => t.partner_id === user().id && t.status === 'pending');
  const outgoing = () => (trades() ?? []).filter((t) => t.initiator_id === user().id && t.status === 'pending');
  const history = () => (trades() ?? []).filter((t) => t.status !== 'pending');

  const act = async (t: Trade, kind: 'accept' | 'reject' | 'cancel') => {
    setBusy(true);
    try {
      if (kind === 'accept') {
        await acceptTrade(t.id, { acceptor_id: user().id });
        toast('Обмен принят', 'ok');
        wallet.refresh();
      } else if (kind === 'reject') {
        await rejectTrade(t.id, user().id);
        toast('Обмен отклонён', 'info');
      } else {
        await cancelTrade(t.id, user().id);
        toast('Обмен отменён', 'info');
      }
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Действие не удалось', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <Button variant="primary" block class="mb12" icon={<IconPlus size={16} />} onClick={openNewTrade}>
        Предложить обмен
      </Button>

      <div class="seg mb12">
        <button classList={{ on: tab() === 'in' }} onClick={() => setTab('in')}>
          Входящие {incoming().length > 0 ? `· ${incoming().length}` : ''}
        </button>
        <button classList={{ on: tab() === 'out' }} onClick={() => setTab('out')}>
          Исходящие {outgoing().length > 0 ? `· ${outgoing().length}` : ''}
        </button>
      </div>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={trades()} fallback={<div class="sk" style={{ height: '220px', 'border-radius': '16px' }} />}>
          <Show
            when={(tab() === 'in' ? incoming() : outgoing()).length > 0 || history().length > 0}
            fallback={
              <EmptyState
                icon={<IconSwap size={26} />}
                title="Обменов нет"
                note="Нажми «Предложить обмен» или зайди в профиль игрока — предложения появятся здесь."
              />
            }
          >
            <Show when={(tab() === 'in' ? incoming() : outgoing()).length > 0} fallback={undefined}>
              <div style={{ display: 'grid', gap: '10px' }}>
                <For each={tab() === 'in' ? incoming() : outgoing()}>
                  {(t) => (
                    <TradeCard
                      trade={t}
                      incoming={tab() === 'in'}
                      busy={busy()}
                      onAccept={() => act(t, 'accept')}
                      onReject={() => act(t, 'reject')}
                      onCancel={() => act(t, 'cancel')}
                    />
                  )}
                </For>
              </div>
            </Show>

            <Show when={history().length > 0}>
              <div class="sec">
                <h2>История</h2>
              </div>
              <div style={{ display: 'grid', gap: '10px' }}>
                <For each={history()}>
                  {(t) => <TradeCard trade={t} incoming={t.partner_id === user().id} busy={busy()} />}
                </For>
              </div>
            </Show>
          </Show>
        </Show>
      </Show>

      <Sheet open={newOpen()} title="Предложить обмен" onClose={() => setNewOpen(false)}>
        <Show
          when={partner()}
          fallback={
            <div class="sheet-grid">
              <div class="flex g8">
                <input
                  class="input grow"
                  placeholder="Ник игрока (@username)"
                  value={playerQ()}
                  onInput={(e) => setPlayerQ(e.currentTarget.value)}
                  onKeyDown={(e) => e.key === 'Enter' && findPlayers()}
                />
                <Button variant="soft" icon={<IconSearch size={15} />} onClick={findPlayers}>Найти</Button>
              </div>
              <Show when={players().length > 0} fallback={<div class="small dim center">Других игроков не найдено</div>}>
                <div class="card card-tight">
                  <For each={players()}>
                    {(pl) => (
                      <div class="row" style={{ cursor: 'pointer' }} onClick={() => pickPartner(pl)}>
                        <div class="grow ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>
                          {pl.username ? `@${pl.username}` : pl.first_name ?? 'Игрок'}
                        </div>
                        <span class="small dim">{pl.level} ур.</span>
                        <span class="num small" style={{ color: 'var(--gold-2)' }}>{fmt(pl.cr)} CR</span>
                      </div>
                    )}
                  </For>
                </div>
              </Show>
            </div>
          }
        >
          {(p) => (
            <div class="sheet-grid">
              <div class="flex between">
                <span class="small muted">
                  Партнёр: <b style={{ color: 'var(--tx-1)' }}>{p().username ? `@${p().username}` : p().first_name}</b>
                </span>
                <Button variant="soft" size="sm" onClick={() => setPartner(null)}>Сменить</Button>
              </div>

              <div class="card card-tight">
                <div class="small" style={{ 'font-weight': 700 }}>Ты отдаёшь</div>
                <input
                  class="input mt8"
                  type="number"
                  placeholder="Доплата CR (если нужно)"
                  value={myCr()}
                  onInput={(e) => setMyCr(e.currentTarget.value)}
                />
                <Show when={myInv().length > 0} fallback={<div class="small dim mt8">У тебя нет свободных предметов</div>}>
                  <div class="chips-wrap mt8">
                    <For each={myInv()}>
                      {(it) => (
                        <button
                          class="chip"
                          classList={{ on: mySelected().includes(it.id) }}
                          onClick={() => toggleId(mySelected(), setMySelected, it.id)}
                        >
                          {it.item_name}
                        </button>
                      )}
                    </For>
                  </div>
                </Show>
              </div>

              <div class="card card-tight">
                <div class="small" style={{ 'font-weight': 700 }}>Ты просишь</div>
                <input
                  class="input mt8"
                  type="number"
                  placeholder="Запросить CR (если нужно)"
                  value={theirCr()}
                  onInput={(e) => setTheirCr(e.currentTarget.value)}
                />
                <Show when={partnerInv().length > 0} fallback={<div class="small dim mt8">У игрока нет свободных предметов</div>}>
                  <div class="chips-wrap mt8">
                    <For each={partnerInv()}>
                      {(it) => (
                        <button
                          class="chip"
                          classList={{ on: theirSelected().includes(it.id) }}
                          onClick={() => toggleId(theirSelected(), setTheirSelected, it.id)}
                        >
                          {it.name}
                        </button>
                      )}
                    </For>
                  </div>
                </Show>
              </div>

              <Button variant="primary" block disabled={sending()} onClick={submitNewTrade}>
                {sending() ? 'Отправляем…' : 'Отправить предложение'}
              </Button>
            </div>
          )}
        </Show>
      </Sheet>
    </div>
  );
}

function TradeCard(props: {
  trade: Trade;
  incoming: boolean;
  busy?: boolean;
  onAccept?: () => void;
  onReject?: () => void;
  onCancel?: () => void;
}) {
  const pending = () => props.trade.status === 'pending';
  return (
    <div class="card card-tight">
      <div class="flex between g8 mb8">
        <div class="flex g8" style={{ 'min-width': 0 }}>
          <span class="ico"><IconSwap size={16} /></span>
          <div class="ellip" style={{ 'font-weight': 700, 'font-size': '13px', 'min-width': 0 }}>
            {props.trade.items_summary ?? 'Обмен предметами и CR'}
          </div>
        </div>
        <span
          class="chip-tag"
          style={{ '--rc': pending() ? 'var(--gold)' : props.trade.status === 'completed' ? 'var(--green)' : 'var(--tx-3)' }}
        >
          {STATUS_LABEL[props.trade.status] ?? props.trade.status}
        </span>
      </div>
      <div class="small dim">
        {props.incoming ? 'От ' : 'Для '}«{props.incoming ? props.trade.initiator_name ?? props.trade.initiator_id.slice(0, 8) : props.trade.partner_name ?? props.trade.partner_id.slice(0, 8)}» · {timeAgo(props.trade.created_at)}
      </div>
      <Show when={props.trade.cr_from_initiator > 0 || props.trade.cr_from_partner > 0}>
        <div class="flex g16 mt8">
          <Show when={props.trade.cr_from_initiator > 0}>
            <span class="small num" style={{ color: 'var(--gold-2)' }}>От инициатора: {fmt(props.trade.cr_from_initiator)} CR</span>
          </Show>
          <Show when={props.trade.cr_from_partner > 0}>
            <span class="small num" style={{ color: 'var(--tx-2)' }}>От партнёра: {fmt(props.trade.cr_from_partner)} CR</span>
          </Show>
        </div>
      </Show>
      <Show when={pending()}>
        <div class="flex g8 mt12">
          <Show
            when={props.incoming}
            fallback={
              <Button variant="soft" block disabled={props.busy} onClick={props.onCancel}>
                Отменить
              </Button>
            }
          >
            <Button variant="success" class="grow" icon={<IconCheck size={15} />} disabled={props.busy} onClick={props.onAccept}>
              Принять
            </Button>
            <Button variant="soft" class="grow" icon={<IconClose size={15} />} disabled={props.busy} onClick={props.onReject}>
              Отклонить
            </Button>
          </Show>
        </div>
      </Show>
    </div>
  );
}
