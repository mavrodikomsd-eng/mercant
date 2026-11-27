import { createMemo, createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, DropReveal, EmptyState, ErrorState, ItemGlyph, ItemTile, Sheet } from '../components';
import { cancelListing, craftItems, createAuction, createListing, getInventory, sellToNpc, smeltDuplicates, toggleItemLock, type InventoryItem } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { conditionLabel, fmt, timeAgo } from '../lib/format';
import { RARITIES, rarityClass, rarityLabel } from '../lib/rarity';
import { go } from '../lib/nav';
import { IconBox, IconCoins, IconSparkle, IconTag } from '../lib/icons';

const SMELT_BONUS: Record<string, number> = {
  common: 150,
  uncommon: 300,
  rare: 600,
  epic: 1200,
  legendary: 2500,
};

const CRAFT_RECIPE: Record<string, { next: string; cost: number }> = {
  common: { next: 'uncommon', cost: 150 },
  uncommon: { next: 'rare', cost: 400 },
  rare: { next: 'epic', cost: 1000 },
  epic: { next: 'legendary', cost: 2500 },
};

export default function Inventory() {
  const [items, setItems] = createSignal<InventoryItem[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [filter, setFilter] = createSignal<string>('all');
  const [selected, setSelected] = createSignal<InventoryItem | null>(null);
  const [sheetMode, setSheetMode] = createSignal<'detail' | 'list' | 'auction'>('detail');
  const [price, setPrice] = createSignal('');
  const [aucStep, setAucStep] = createSignal('100');
  const [aucHours, setAucHours] = createSignal(6);
  const [aucChannel, setAucChannel] = createSignal(true);
  const [craftRarity, setCraftRarity] = createSignal<string | null>(null);
  const [craftPick, setCraftPick] = createSignal<string[]>([]);
  const [craftWon, setCraftWon] = createSignal<{ item_name: string; rarity: string } | null>(null);
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setItems(null);
    getInventory(user().id)
      .then(setItems)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const filtered = createMemo(() => {
    const list = items() ?? [];
    return filter() === 'all' ? list : list.filter((i) => i.item_rarity === filter());
  });

  // Дубликаты: группы одинаковых предметов (по имени) с двумя и более экземплярами
  const duplicates = createMemo(() => {
    const groups = new Map<string, InventoryItem[]>();
    for (const it of items() ?? []) {
      if (it.is_listed || it.is_locked) continue;
      const arr = groups.get(it.item_name) ?? [];
      arr.push(it);
      groups.set(it.item_name, arr);
    }
    return [...groups.entries()]
      .filter(([, arr]) => arr.length >= 2)
      .map(([name, arr]) => ({ name, instances: arr, rarity: arr[0].item_rarity }));
  });

  const craftGroups = createMemo(() => {
    const groups = new Map<string, InventoryItem[]>();
    for (const it of items() ?? []) {
      if (it.is_listed || it.is_locked || !CRAFT_RECIPE[it.item_rarity]) continue;
      const arr = groups.get(it.item_rarity) ?? [];
      arr.push(it);
      groups.set(it.item_rarity, arr);
    }
    return [...groups.entries()]
      .filter(([, arr]) => arr.length >= 3)
      .map(([rarity, arr]) => ({ rarity, instances: arr, recipe: CRAFT_RECIPE[rarity] }));
  });

  const openCraft = (rarity: string, list: InventoryItem[]) => {
    setCraftRarity(rarity);
    setCraftPick(list.slice(0, 3).map((x) => x.id));
  };

  const toggleCraftItem = (id: string) => {
    const cur = craftPick();
    if (cur.includes(id)) {
      setCraftPick(cur.filter((x) => x !== id));
    } else if (cur.length < 3) {
      setCraftPick([...cur, id]);
    } else {
      setCraftPick([...cur.slice(1), id]);
    }
  };

  const confirmCraft = async () => {
    const ids = craftPick();
    if (ids.length !== 3 || busy()) return;
    setBusy(true);
    try {
      const r = await craftItems(ids);
      wallet.set(r.balance_after);
      setCraftRarity(null);
      setCraftWon({ item_name: r.item_name, rarity: r.rarity });
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Синтез не удался', 'err');
    }
    setBusy(false);
  };

  const submitAuction = async () => {
    const v = selected();
    if (!v || busy()) return;
    const sp = parseInt(price(), 10);
    const st = parseInt(aucStep(), 10) || 100;
    if (!Number.isFinite(sp) || sp < 100) return toast('Стартовая цена — от 100 CR', 'err');
    setBusy(true);
    try {
      await createAuction({
        item_instance_id: v.id,
        start_price: sp,
        min_step: Math.max(10, st),
        duration_hours: aucHours(),
        announce_channel: aucChannel(),
      });
      toast(`«${v.item_name}» выставлен на аукцион!`);
      setSelected(null);
      setSheetMode('detail');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось создать аукцион', 'err');
    }
    setBusy(false);
  };

  const smelt = async (name: string, instances: InventoryItem[]) => {
    if (busy()) return;
    setBusy(true);
    try {
      const r = await smeltDuplicates(instances[0].id, instances[1].id);
      toast(`Переплавка «${r.item_name}»: +${fmt(r.bonus_cr)} CR`, 'ok');
      wallet.set(r.balance_after);
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Переплавка не удалась', 'err');
    }
    setBusy(false);
  };

  const totalValue = () => (items() ?? []).reduce((s, i) => s + i.item_base_price, 0);

  const openItem = (v: InventoryItem) => {
    setSelected(v);
    setSheetMode('detail');
  };

  const sellNpc = async () => {
    const v = selected();
    if (!v) return;
    setBusy(true);
    try {
      const r = await sellToNpc({ user_id: user().id, instance_id: v.id });
      toast(`«${v.item_name}» продан скупщику за ${fmt(r.sell_price_cr)} CR`);
      setSelected(null);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Продажа не удалась', 'err');
    }
    setBusy(false);
  };

  const submitListing = async () => {
    const v = selected();
    if (!v) return;
    const p = parseInt(price(), 10);
    if (!Number.isFinite(p) || p <= 0) return toast('Введите цену лота', 'err');
    setBusy(true);
    try {
      await createListing({ seller_id: user().id, item_instance_id: v.id, price: p });
      toast(`«${v.item_name}» выставлен за ${fmt(p)} CR`);
      setSelected(null);
      setSheetMode('detail');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось выставить лот', 'err');
    }
    setBusy(false);
  };

  const toggleLock = async () => {
    const v = selected();
    if (!v || busy()) return;
    setBusy(true);
    try {
      const r = await toggleItemLock(v.id);
      toast(r.is_locked ? 'Замок поставлен — предмет защищён' : 'Замок снят');
      setSelected({ ...v, is_locked: r.is_locked });
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось изменить замок', 'err');
    }
    setBusy(false);
  };

  const unlist = async () => {
    const v = selected();
    if (!v?.listing_id) return;
    setBusy(true);
    try {
      await cancelListing(v.listing_id, user().id);
      toast(`«${v.item_name}» снят с рынка`);
      setSelected(null);
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось снять лот', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <div class="flex between mt4 mb12">
        <div>
          <span class="num" style={{ 'font-size': '20px', 'font-weight': 600 }}>
            {items() ? filtered().length : '…'}
          </span>
          <span class="small dim"> предметов</span>
        </div>
        <div class="end">
          <span class="num" style={{ 'font-size': '15px', color: 'var(--gold-2)', 'font-weight': 600 }}>
            {items() ? fmt(totalValue()) : '…'}
          </span>
          <div class="stat-l">
            оценка полки ·{' '}
            <button
              class="small"
              style={{ background: 'none', border: 'none', padding: 0, color: 'var(--gold-2)', cursor: 'pointer', 'text-decoration': 'underline' }}
              onClick={() => go('/catalog')}
            >
              все предметы
            </button>
          </div>
        </div>
      </div>

      <div class="chips no-sb mb12">
        <button class="chip" classList={{ on: filter() === 'all' }} onClick={() => setFilter('all')}>
          Все
        </button>
        <For each={[...RARITIES]}>
          {(r) => (
            <button class="chip" classList={{ on: filter() === r }} onClick={() => setFilter(r)}>
              {rarityLabel(r)}
            </button>
          )}
        </For>
      </div>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show
          when={items()}
          fallback={
            <div class="tile-grid">
              {Array.from({ length: 6 }, () => (
                <div class="sk" style={{ height: '158px', 'border-radius': '16px' }} />
              ))}
            </div>
          }
        >
          <Show
            when={filtered().length > 0}
            fallback={
              <EmptyState
                icon={<IconBox size={26} />}
                title={filter() === 'all' ? 'Инвентарь пуст' : 'Таких предметов нет'}
                note={
                  filter() === 'all'
                    ? 'Загляните в NPC-магазин или на рынок, чтобы приобрести первые предметы.'
                    : 'Попробуйте другой фильтр редкости.'
                }
                action={
                  filter() === 'all' ? (
                    <Button variant="primary" onClick={() => go('/npc-shop')}>
                      В NPC-магазин
                    </Button>
                  ) : undefined
                }
              />
            }
          >
            <div class="tile-grid">
              <For each={filtered()}>
                {(v) => (
                  <ItemTile
                    name={v.item_name}
                    rarity={v.item_rarity}
                    note={v.is_listed ? 'На рынке' : v.is_locked ? '🔒 Замок' : conditionLabel(v.condition)}
                    onClick={() => openItem(v)}
                  />
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      {/* Переплавка дубликатов: два одинаковых → один + CR-бонус */}
      <Show when={duplicates().length > 0}>
        <div class="sec mt16">
          <h2>Переплавка дубликатов</h2>
        </div>
        <Card class="card-tight">
          <div class="small dim mb8" style={{ 'line-height': 1.45 }}>
            Два одинаковых предмета сплавляются в один — лишний исчезает, за редкость начисляется CR.
          </div>
          <For each={duplicates()}>
            {(g) => (
              <div class="row">
                <span class="tile-icon" style={{ width: '40px', height: '40px', flex: 'none' }}>
                  <ItemGlyph name={g.name} size={24} />
                </span>
                <div class="grow" style={{ 'min-width': 0 }}>
                  <div class="ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>
                    {g.name} <span class="small dim">×{g.instances.length}</span>
                  </div>
                  <div class="small dim">{rarityLabel(g.rarity)} · +{fmt(SMELT_BONUS[g.rarity] ?? 150)} CR</div>
                </div>
                <Button variant="soft" size="sm" disabled={busy()} onClick={() => smelt(g.name, g.instances)}>
                  Сплавить
                </Button>
              </div>
            )}
          </For>
        </Card>
      </Show>

      {/* Синтез редкости: 3 предмета одной редкости + CR → 1 предмет следующей редкости */}
      <Show when={craftGroups().length > 0}>
        <div class="sec mt16">
          <h2>Синтез редкости (3 → 1)</h2>
        </div>
        <Card class="card-tight">
          <div class="small dim mb8" style={{ 'line-height': 1.45 }}>
            Объедини 3 любых предмета одной редкости с доплатой CR, чтобы получить случайный предмет на ступень реже.
          </div>
          <For each={craftGroups()}>
            {(g) => (
              <div class="row">
                <span class="ico" style={{ color: 'var(--gold)' }}>
                  <IconSparkle size={18} />
                </span>
                <div class="grow" style={{ 'min-width': 0 }}>
                  <div style={{ 'font-weight': 650, 'font-size': '13px' }}>
                    {rarityLabel(g.rarity)} → {rarityLabel(g.recipe.next)}
                  </div>
                  <div class="small dim">
                    Доступно {g.instances.length} шт. · стоимость {fmt(g.recipe.cost)} CR
                  </div>
                </div>
                <Button variant="primary" size="sm" disabled={busy()} onClick={() => openCraft(g.rarity, g.instances)}>
                  Синтез
                </Button>
              </div>
            )}
          </For>
        </Card>
      </Show>

      {/* Карточка предмета */}
      <Sheet open={!!selected() && sheetMode() === 'detail'} title="Предмет" onClose={() => setSelected(null)}>
        <Show when={selected()} keyed>
          {(v) => (
            <ItemDetail
              item={v}
              busy={busy()}
              onSell={sellNpc}
              onList={() => {
                setSheetMode('list');
                setPrice(String(Math.round(v.item_base_price * 0.9)));
              }}
              onAuction={() => {
                setSheetMode('auction');
                setPrice(String(Math.max(100, Math.round(v.item_base_price * 0.6))));
                setAucStep('100');
                setAucHours(6);
              }}
              onUnlist={unlist}
              onToggleLock={toggleLock}
            />
          )}
        </Show>
      </Sheet>

      {/* Выставление на рынок */}
      <Sheet open={!!selected() && sheetMode() === 'list'} title="Выставить на рынок" onClose={() => setSheetMode('detail')}>
        <Show when={selected()} keyed>
          {(v) => (
            <>
              <div class="small dim mb12">
                Комиссия рынка 5%. При цене лота {fmt(parseInt(price(), 10) || 0)} CR вы получите{' '}
                {fmt(Math.round((parseInt(price(), 10) || 0) * 0.95))} CR.
              </div>
              <label class="label">Цена, CR</label>
              <input class="input" inputmode="numeric" value={price()} onInput={(e) => setPrice(e.currentTarget.value)} />
              <Button variant="primary" block class="mt16" disabled={busy()} onClick={submitListing}>
                {busy() ? 'Выставляем…' : 'Выставить лот'}
              </Button>
            </>
          )}
        </Show>
      </Sheet>

      {/* Создание аукциона */}
      <Sheet open={!!selected() && sheetMode() === 'auction'} title="Выставить на аукцион" onClose={() => setSheetMode('detail')}>
        <Show when={selected()} keyed>
          {(v) => (
            <>
              <div class="small dim mb10">
                Предмет «{v.item_name}». При продаже удерживается комиссия рынка 5% (3% с Premium).
              </div>
              <label class="label">Стартовая цена, CR (мин. 100)</label>
              <input class="input mb10" inputmode="numeric" value={price()} onInput={(e) => setPrice(e.currentTarget.value)} />
              <label class="label">Минимальный шаг ставки, CR</label>
              <input class="input mb10" inputmode="numeric" value={aucStep()} onInput={(e) => setAucStep(e.currentTarget.value)} />
              <label class="label">Длительность</label>
              <div class="chips no-sb mb12">
                <For each={[1, 3, 6, 12, 24]}>
                  {(h) => (
                    <button class="chip" classList={{ on: aucHours() === h }} onClick={() => setAucHours(h)}>
                      {h} ч
                    </button>
                  )}
                </For>
              </div>
              <label class="flex g8 small muted mb12" style={{ cursor: 'pointer' }}>
                <input type="checkbox" checked={aucChannel()} onChange={(e) => setAucChannel(e.currentTarget.checked)} />
                <span>Анонсировать в Telegram-канал</span>
              </label>
              <Button variant="primary" block disabled={busy()} onClick={submitAuction}>
                {busy() ? 'Запускаем…' : 'Запустить аукцион'}
              </Button>
            </>
          )}
        </Show>
      </Sheet>

      {/* Выбор предметов для синтеза */}
      <Sheet open={!!craftRarity()} title="Синтез редкости (3 → 1)" onClose={() => setCraftRarity(null)}>
        <Show when={craftRarity()}>
          {(rar) => {
            const recipe = CRAFT_RECIPE[rar()];
            const pool = () => (items() ?? []).filter((it) => !it.is_listed && it.item_rarity === rar());
            return (
              <>
                <div class="small muted mb10" style={{ 'line-height': 1.45 }}>
                  Выбери 3 предмета ({craftPick().length} / 3): получишь случайный предмет редкости «{rarityLabel(recipe.next)}». Стоимость: <b>{fmt(recipe.cost)} CR</b>.
                </div>
                <div style={{ display: 'grid', gap: '6px', 'max-height': '240px', 'overflow-y': 'auto' }}>
                  <For each={pool()}>
                    {(it) => {
                      const on = () => craftPick().includes(it.id);
                      return (
                        <button
                          class="qa"
                          classList={{ on: on() }}
                          style={{ width: '100%', 'text-align': 'left' }}
                          onClick={() => toggleCraftItem(it.id)}
                        >
                          <span class="ico"><ItemGlyph name={it.item_name} size={20} /></span>
                          <span class="grow small">{it.item_name}</span>
                          <span class="small num">{on() ? '✓' : ''}</span>
                        </button>
                      );
                    }}
                  </For>
                </div>
                <Button
                  variant="primary"
                  block
                  class="mt16"
                  disabled={busy() || craftPick().length !== 3}
                  onClick={confirmCraft}
                >
                  {busy() ? 'Синтезируем…' : `Синтезировать за ${fmt(recipe.cost)} CR`}
                </Button>
              </>
            );
          }}
        </Show>
      </Sheet>

      <DropReveal
        open={!!craftWon()}
        title="Синтез удался!"
        item={craftWon() ? { name: craftWon()!.item_name, rarity: craftWon()!.rarity } : null}
        onClose={() => setCraftWon(null)}
      />
    </div>
  );
}

function ItemDetail(props: {
  item: InventoryItem;
  busy: boolean;
  onSell: () => void;
  onList: () => void;
  onAuction: () => void;
  onUnlist: () => void;
  onToggleLock: () => void;
}) {
  const sellPrice = () => Math.max(1, Math.round(props.item.item_base_price * 0.3));
  return (
    <div class={`r-${props.item.item_rarity}`}>
      <div class="flex g12 mb12">
        <div class="tile-icon" style={{ width: '64px', height: '64px', flex: 'none', 'border-radius': '14px' }}>
          <ItemGlyph name={props.item.item_name} size={34} />
        </div>
        <div class="grow">
          <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{props.item.item_name}</div>
          <div class="small dim" style={{ 'line-height': 1.45 }}>
            {props.item.item_description}
          </div>
        </div>
      </div>
      <div class="flex g8 mb12">
        <span class="chip-tag">{rarityLabel(props.item.item_rarity)}</span>
        <span class="chip-tag" style={{ '--rc': 'var(--tx-2)' }}>
          {conditionLabel(props.item.condition)}
        </span>
        <Show when={props.item.is_listed}>
          <span class="chip-tag" style={{ '--rc': 'var(--gold)' }}>
            На рынке
          </span>
        </Show>
        <Show when={props.item.is_locked}>
          <span class="chip-tag" style={{ '--rc': 'var(--green)' }}>
            🔒 Защищён
          </span>
        </Show>
      </div>
      <div class="row">
        <span class="small dim grow">Базовая цена</span>
        <span class="num small">{fmt(props.item.item_base_price)} CR</span>
      </div>
      <div class="row">
        <span class="small dim grow">Получено</span>
        <span class="small">
          {timeAgo(props.item.acquired_at)} · {props.item.acquired_from}
        </span>
      </div>
      <Show
        when={!props.item.is_listed}
        fallback={
          <Button variant="soft" block class="mt16" disabled={props.busy} onClick={props.onUnlist}>
            Снять с рынка
          </Button>
        }
      >
        <div class="flex g8 mt16">
          <Button variant="success" class="grow" icon={<IconCoins size={16} />} disabled={props.busy || !!props.item.is_locked} onClick={props.onSell}>
            Скупщику (~{fmt(sellPrice())} CR)
          </Button>
          <Button variant="soft" class="grow" icon={<IconTag size={16} />} disabled={props.busy || !!props.item.is_locked} onClick={props.onList}>
            На рынок
          </Button>
          <Button variant="soft" class="grow" icon={<IconSparkle size={16} />} disabled={props.busy || !!props.item.is_locked} onClick={props.onAuction}>
            Аукцион
          </Button>
        </div>
        <Button variant="soft" block class="mt8" disabled={props.busy} onClick={props.onToggleLock}>
          {props.item.is_locked ? '🔓 Снять замок' : '🔒 Защитить от продажи и крафта'}
        </Button>
      </Show>
    </div>
  );
}
