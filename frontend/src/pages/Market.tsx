import { createMemo, createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, ItemGlyph, Sheet } from '../components';
import { go } from '../lib/nav';
import {
  bidAuction,
  buyListing,
  cancelAuction,
  cancelListing,
  getAuctions,
  getMarketplace,
  type AuctionPublic,
  type MarketplaceListing,
} from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt, timeAgo, timeLeft } from '../lib/format';
import { rarityClass, rarityLabel } from '../lib/rarity';
import { IconSparkle, IconStore, IconTag } from '../lib/icons';

export default function Market() {
  const [tab, setTab] = createSignal<'listings' | 'auctions'>('listings');
  const [listings, setListings] = createSignal<MarketplaceListing[] | null>(null);
  const [auctions, setAuctions] = createSignal<AuctionPublic[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [query, setQuery] = createSignal('');
  const [confirming, setConfirming] = createSignal<MarketplaceListing | null>(null);
  const [bidding, setBidding] = createSignal<AuctionPublic | null>(null);
  const [bidAmount, setBidAmount] = createSignal('');
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setListings(null);
    setAuctions(null);
    getMarketplace()
      .then(setListings)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
    getAuctions()
      .then(setAuctions)
      .catch(() => setAuctions([]));
  };

  onMount(load);

  const filtered = createMemo(() => {
    const q = query().trim().toLowerCase();
    const list = listings() ?? [];
    if (!q) return list;
    return list.filter((l) => l.item_name.toLowerCase().includes(q) || (l.seller_username ?? '').toLowerCase().includes(q));
  });

  const filteredAuctions = createMemo(() => {
    const q = query().trim().toLowerCase();
    const list = auctions() ?? [];
    if (!q) return list;
    return list.filter((a) => a.item_name.toLowerCase().includes(q) || (a.seller_username ?? '').toLowerCase().includes(q));
  });

  const minNextBid = (a: AuctionPublic) => (a.current_bid === 0 ? a.start_price : a.current_bid + a.min_step);

  const openBid = (a: AuctionPublic) => {
    setBidding(a);
    setBidAmount(String(minNextBid(a)));
  };

  const confirmBid = async () => {
    const a = bidding();
    if (!a || busy()) return;
    const amt = parseInt(bidAmount(), 10);
    if (!Number.isFinite(amt) || amt < minNextBid(a)) {
      return toast(`Минимальная ставка — ${fmt(minNextBid(a))} CR`, 'err');
    }
    if (amt > wallet.balance()) {
      return toast('Недостаточно CR на балансе', 'err');
    }
    setBusy(true);
    try {
      await bidAuction(a.id, amt);
      toast(`Ставка ${fmt(amt)} CR принята!`, 'ok');
      setBidding(null);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ставка не принята', 'err');
    }
    setBusy(false);
  };

  const cancelOwnAuction = async (a: AuctionPublic) => {
    setBusy(true);
    try {
      await cancelAuction(a.id);
      toast(`Аукцион «${a.item_name}» отменён`);
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось отменить аукцион', 'err');
    }
    setBusy(false);
  };

  const isOwn = (l: MarketplaceListing) => l.seller_id === user().id;

  const confirmBuy = async () => {
    const l = confirming();
    if (!l) return;
    if (l.price > wallet.balance()) {
      toast('Недостаточно CR на балансе', 'err');
      setConfirming(null);
      return;
    }
    setBusy(true);
    try {
      const r = await buyListing(l.id, { buyer_id: user().id });
      toast(`«${l.item_name}» куплен за ${fmt(r.price)} CR`);
      setConfirming(null);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Покупка не удалась', 'err');
    }
    setBusy(false);
  };

  const cancelOwn = async (l: MarketplaceListing) => {
    setBusy(true);
    try {
      await cancelListing(l.id, user().id);
      toast(`«${l.item_name}» снят с рынка`);
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось снять лот', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <div class="seg mb12">
        <button classList={{ on: tab() === 'listings' }} onClick={() => setTab('listings')}>
          Объявления
        </button>
        <button classList={{ on: tab() === 'auctions' }} onClick={() => setTab('auctions')}>
          Аукционы {auctions() ? `(${filteredAuctions().filter((a) => a.status === 'active').length})` : ''}
        </button>
      </div>

      <div class="search-wrap mb12">
        <IconStore size={16} />
        <input
          class="input"
          placeholder="Поиск по предметам и продавцам"
          value={query()}
          onInput={(e) => setQuery(e.currentTarget.value)}
        />
      </div>

      <Show when={tab() === 'listings'}>
        <div class="flex between mb12 mt4">
          <span class="small dim">{listings() ? `${filtered().length} активных лотов` : 'Загружаем…'}</span>
          <span class="small dim">комиссия рынка 5%</span>
        </div>

        <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
          <Show
            when={listings()}
            fallback={
              <div style={{ display: 'grid', gap: '10px' }}>
                {Array.from({ length: 4 }, () => (
                  <div class="sk" style={{ height: '76px', 'border-radius': '16px' }} />
                ))}
              </div>
            }
          >
            <Show
              when={filtered().length > 0}
              fallback={
                <EmptyState
                  icon={<IconStore size={26} />}
                  title="Объявлений нет"
                  note="На рынке пока пусто. Выставите свой предмет — или зайдите позже."
                  action={<Button variant="primary" icon={<IconTag size={16} />} onClick={() => go('/inventory')}>Выставить предмет</Button>}
                />
              }
            >
              <div style={{ display: 'grid', gap: '10px' }}>
                <For each={filtered()}>
                  {(l) => (
                    <ListingRow listing={l} own={isOwn(l)} busy={busy()} onBuy={() => setConfirming(l)} onCancel={() => cancelOwn(l)} />
                  )}
                </For>
              </div>
            </Show>
          </Show>
        </Show>
      </Show>

      <Show when={tab() === 'auctions'}>
        <div class="flex between mb12 mt4">
          <span class="small dim">Анти-снайпинг +2 мин в конце</span>
          <button
            class="small"
            style={{ background: 'none', border: 'none', padding: 0, color: 'var(--gold-2)', cursor: 'pointer' }}
            onClick={() => go('/inventory')}
          >
            + Создать аукцион
          </button>
        </div>

        <Show
          when={auctions()}
          fallback={
            <div style={{ display: 'grid', gap: '10px' }}>
              {Array.from({ length: 3 }, () => (
                <div class="sk" style={{ height: '82px', 'border-radius': '16px' }} />
              ))}
            </div>
          }
        >
          <Show
            when={filteredAuctions().length > 0}
            fallback={
              <EmptyState
                icon={<IconSparkle size={26} />}
                title="Аукционов нет"
                note="Выбери предмет в инвентаре и нажми «Аукцион», чтобы запустить торги."
                action={<Button variant="primary" onClick={() => go('/inventory')}>В инвентарь</Button>}
              />
            }
          >
            <div style={{ display: 'grid', gap: '10px' }}>
              <For each={filteredAuctions()}>
                {(a) => {
                  const own = () => a.seller_id === user().id;
                  const active = () => a.status === 'active';
                  const curPrice = () => (a.current_bid > 0 ? a.current_bid : a.start_price);
                  return (
                    <div class={`lrow ${rarityClass(a.item_rarity)}`}>
                      <div class="lrow-ico">
                        <ItemGlyph name={a.item_name} size={26} />
                      </div>
                      <div class="grow" style={{ 'min-width': 0 }}>
                        <div class="ellip" style={{ 'font-weight': 700, 'font-size': '13.5px' }}>{a.item_name}</div>
                        <div class="small dim ellip">
                          {own() ? 'Твой лот' : a.seller_username ?? 'Игрок'} ·{' '}
                          {active() ? `осталось ${timeLeft(a.ends_at)}` : 'завершён'}
                        </div>
                        <div class="small muted ellip">
                          {a.bids_count > 0
                            ? `Лидер: ${a.highest_bidder_name ?? 'игрок'} (${a.bids_count} ст.)`
                            : `Старт: ${fmt(a.start_price)} · шаг +${fmt(a.min_step)}`}
                        </div>
                      </div>
                      <div class="end" style={{ flex: 'none' }}>
                        <div class="num" style={{ 'font-size': '14px', 'font-weight': 600, color: 'var(--gold-2)' }}>
                          {fmt(curPrice())}
                        </div>
                        <Show when={active()}>
                          <Show
                            when={!own()}
                            fallback={
                              <Show when={a.bids_count === 0}>
                                <Button variant="danger" size="sm" class="mt4" disabled={busy()} onClick={() => cancelOwnAuction(a)}>
                                  Отмена
                                </Button>
                              </Show>
                            }
                          >
                            <Button
                              variant="primary"
                              size="sm"
                              class="mt4"
                              disabled={busy() || a.highest_bidder_id === user().id}
                              onClick={() => openBid(a)}
                            >
                              {a.highest_bidder_id === user().id ? 'Лидер' : 'Ставка'}
                            </Button>
                          </Show>
                        </Show>
                      </div>
                    </div>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      {/* Подтверждение покупки */}
      <Sheet open={!!confirming()} title="Покупка" onClose={() => setConfirming(null)}>
        <Show when={confirming()} keyed>
          {(l) => (
            <div class={rarityClass(l.item_rarity)}>
              <div class="flex g12 mb12">
                <div class="tile-icon" style={{ width: '56px', height: '56px', flex: 'none', 'border-radius': '13px' }}>
                  <ItemGlyph name={l.item_name} size={30} />
                </div>
                <div class="grow">
                  <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{l.item_name}</div>
                  <div class="small dim">Продавец: {l.seller_username ?? 'неизвестно'}</div>
                </div>
              </div>
              <div class="row">
                <span class="small dim grow">Цена лота</span>
                <span class="num small">{fmt(l.price)} CR</span>
              </div>
              <div class="row">
                <span class="small dim grow">Редкость</span>
                <span class="small">{rarityLabel(l.item_rarity)}</span>
              </div>
              <div class="row">
                <span class="small dim grow">Ваш баланс</span>
                <span class="num small">{fmt(wallet.balance())} CR</span>
              </div>
              <Button variant="primary" block class="mt16" disabled={busy()} onClick={confirmBuy}>
                {busy() ? 'Покупаем…' : `Купить за ${fmt(l.price)} CR`}
              </Button>
            </div>
          )}
        </Show>
      </Sheet>

      {/* Ставка на аукционе */}
      <Sheet open={!!bidding()} title="Сделать ставку" onClose={() => setBidding(null)}>
        <Show when={bidding()} keyed>
          {(a) => (
            <div class={rarityClass(a.item_rarity)}>
              <div class="flex g12 mb12">
                <div class="tile-icon" style={{ width: '56px', height: '56px', flex: 'none', 'border-radius': '13px' }}>
                  <ItemGlyph name={a.item_name} size={30} />
                </div>
                <div class="grow">
                  <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{a.item_name}</div>
                  <div class="small dim">Осталось: {timeLeft(a.ends_at)}</div>
                </div>
              </div>
              <div class="row">
                <span class="small dim grow">{a.current_bid > 0 ? 'Текущая ставка' : 'Стартовая цена'}</span>
                <span class="num small">{fmt(a.current_bid > 0 ? a.current_bid : a.start_price)} CR</span>
              </div>
              <div class="row">
                <span class="small dim grow">Минимальная следующая</span>
                <span class="num small" style={{ color: 'var(--gold-2)' }}>{fmt(minNextBid(a))} CR</span>
              </div>
              <label class="label mt10">Твоя ставка, CR</label>
              <input class="input" inputmode="numeric" value={bidAmount()} onInput={(e) => setBidAmount(e.currentTarget.value)} />
              <div class="small dim mt8">
                Сумма замораживается до конца торгов; если её перебьют — CR сразу вернутся на баланс.
              </div>
              <Button variant="primary" block class="mt16" disabled={busy()} onClick={confirmBid}>
                {busy() ? 'Ставим…' : `Поставить ${fmt(parseInt(bidAmount(), 10) || 0)} CR`}
              </Button>
            </div>
          )}
        </Show>
      </Sheet>
    </div>
  );
}

function ListingRow(props: {
  listing: MarketplaceListing;
  own: boolean;
  busy: boolean;
  onBuy: () => void;
  onCancel: () => void;
}) {
  return (
    <div class={`lrow ${rarityClass(props.listing.item_rarity)}`}>
      <div class="lrow-ico">
        <ItemGlyph name={props.listing.item_name} size={26} />
      </div>
      <div class="grow" style={{ 'min-width': 0 }}>
        <div class="ellip" style={{ 'font-weight': 700, 'font-size': '13.5px' }}>{props.listing.item_name}</div>
        <div class="small dim ellip">
          {props.own ? 'Ваш лот' : props.listing.seller_username} · {timeAgo(props.listing.created_at)}
        </div>
      </div>
      <div class="end" style={{ 'flex': 'none' }}>
        <div class="num" style={{ 'font-size': '14px', 'font-weight': 600, color: 'var(--gold-2)' }}>
          {fmt(props.listing.price)}
        </div>
        <Show
          when={!props.own}
          fallback={
            <Button variant="danger" size="sm" disabled={props.busy} onClick={props.onCancel}>
              Снять
            </Button>
          }
        >
          <Button variant="primary" size="sm" class="mt4" onClick={props.onBuy}>
            Купить
          </Button>
        </Show>
      </div>
    </div>
  );
}
