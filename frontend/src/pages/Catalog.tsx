import { createMemo, createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, ErrorState, ItemGlyph, Sheet } from '../components';
import { getInventory, getItems, type InventoryItem, type Item } from '../lib/api';
import { useUserStore } from '../stores/user';
import { fmt } from '../lib/format';
import { RARITIES, rarityClass, rarityLabel } from '../lib/rarity';
import { IconBox, IconCheck, IconSearch } from '../lib/icons';

export default function Catalog() {
  const [items, setItems] = createSignal<Item[] | null>(null);
  const [owned, setOwned] = createSignal<InventoryItem[]>([]);
  const [error, setError] = createSignal<string | null>(null);
  const [filter, setFilter] = createSignal<string>('all');
  const [onlyMissing, setOnlyMissing] = createSignal(false);
  const [q, setQ] = createSignal('');
  const [selected, setSelected] = createSignal<Item | null>(null);
  const { user } = useUserStore();

  const load = () => {
    setError(null);
    setItems(null);
    getItems()
      .then((list) => setItems(list.filter((x) => x.is_active)))
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить каталог'));
    getInventory(user().id)
      .then(setOwned)
      .catch(() => setOwned([]));
  };

  onMount(load);

  const ownedCounts = createMemo(() => {
    const map = new Map<string, number>();
    for (const it of owned()) {
      map.set(it.item_id, (map.get(it.item_id) ?? 0) + 1);
    }
    return map;
  });

  const collectedUnique = createMemo(() => {
    const list = items() ?? [];
    const map = ownedCounts();
    return list.filter((it) => (map.get(it.id) ?? 0) > 0).length;
  });

  const filtered = createMemo(() => {
    const list = items() ?? [];
    const map = ownedCounts();
    const query = q().trim().toLowerCase();
    return list
      .filter((it) => (filter() === 'all' ? true : it.rarity === filter()))
      .filter((it) => (!onlyMissing() ? true : (map.get(it.id) ?? 0) === 0))
      .filter((it) => (!query ? true : it.name.toLowerCase().includes(query)))
      .sort((a, b) => a.base_price - b.base_price);
  });

  return (
    <div class="page">
      <Card tight class="mb12 flex between">
        <div>
          <div style={{ 'font-weight': 700, 'font-size': '14px' }}>Энциклопедия предметов</div>
          <div class="small dim">Собрано видов: {items() ? `${collectedUnique()} / ${items()!.length}` : '…'}</div>
        </div>
        <button
          class="chip"
          classList={{ on: onlyMissing() }}
          onClick={() => setOnlyMissing(!onlyMissing())}
        >
          {onlyMissing() ? 'Недостающие ✓' : 'Только недостающие'}
        </button>
      </Card>

      <div class="search-wrap mb10">
        <IconSearch size={16} />
        <input
          class="input"
          placeholder="Поиск предмета по названию"
          value={q()}
          onInput={(e) => setQ(e.currentTarget.value)}
        />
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
            fallback={<EmptyState icon={<IconBox size={26} />} title="Ничего не найдено" note="Попробуй сбросить фильтр." />}
          >
            <div class="tile-grid">
              <For each={filtered()}>
                {(it) => {
                  const cnt = () => ownedCounts().get(it.id) ?? 0;
                  return (
                    <button class={`tile ${rarityClass(it.rarity)}`} onClick={() => setSelected(it)}>
                      <div class="tile-icon">
                        <ItemGlyph name={it.name} size={40} />
                        <Show when={cnt() > 0}>
                          <span
                            class="chip-tag"
                            style={{
                              position: 'absolute',
                              top: '6px',
                              right: '6px',
                              'font-size': '10px',
                              '--rc': 'var(--green)',
                            }}
                          >
                            <IconCheck size={10} /> ×{cnt()}
                          </span>
                        </Show>
                        <Show when={it.available_until}>
                          <span
                            class="chip-tag"
                            style={{
                              position: 'absolute',
                              top: '6px',
                              left: '6px',
                              'font-size': '10px',
                              '--rc': 'var(--gold)',
                            }}
                          >
                            Лимит
                          </span>
                        </Show>
                      </div>
                      <div class="tile-name">{it.name}</div>
                      <div class="tile-meta">
                        <span class="chip-tag">{rarityLabel(it.rarity)}</span>
                        <span class="num small" style={{ color: 'var(--gold-2)' }}>{fmt(it.base_price)} CR</span>
                      </div>
                    </button>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      <Sheet open={!!selected()} title="О предмете" onClose={() => setSelected(null)}>
        <Show when={selected()} keyed>
          {(it) => {
            const cnt = ownedCounts().get(it.id) ?? 0;
            const minSell = Math.max(1, Math.round(it.base_price * 0.18));
            const maxSell = Math.max(1, Math.round(it.base_price * 0.54));
            return (
              <div class={rarityClass(it.rarity)}>
                <div class="flex g12 mb12">
                  <div class="tile-icon" style={{ width: '64px', height: '64px', flex: 'none', 'border-radius': '14px' }}>
                    <ItemGlyph name={it.name} size={36} />
                  </div>
                  <div class="grow">
                    <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{it.name}</div>
                    <div class="small dim" style={{ 'line-height': 1.4 }}>{it.description}</div>
                  </div>
                </div>
                <div class="row">
                  <span class="small dim grow">Редкость</span>
                  <span class="chip-tag">{rarityLabel(it.rarity)}</span>
                </div>
                <div class="row">
                  <span class="small dim grow">Цена в NPC-магазине</span>
                  <span class="num small">{fmt(it.base_price)} CR</span>
                </div>
                <div class="row">
                  <span class="small dim grow">Скупщик даёт</span>
                  <span class="num small">{fmt(minSell)} – {fmt(maxSell)} CR</span>
                </div>
                <div class="row">
                  <span class="small dim grow">У тебя в инвентаре</span>
                  <span class="num small" style={{ color: cnt > 0 ? 'var(--green)' : 'var(--tx-3)' }}>
                    {cnt > 0 ? `${cnt} шт.` : 'Нет'}
                  </span>
                </div>
                <Button variant="soft" block class="mt16" onClick={() => setSelected(null)}>
                  Закрыть
                </Button>
              </div>
            );
          }}
        </Show>
      </Sheet>
    </div>
  );
}
