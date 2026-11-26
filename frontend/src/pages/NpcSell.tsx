import { createMemo, createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, ItemGlyph, Sheet } from '../components';
import { getInventory, getNpcShop, sellToNpc, type InventoryItem, type NpcShopItem } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { conditionLabel, fmt } from '../lib/format';
import { rarityClass } from '../lib/rarity';
import { IconCoins, IconInfo } from '../lib/icons';

export default function NpcSell() {
  const [items, setItems] = createSignal<InventoryItem[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [confirming, setConfirming] = createSignal<InventoryItem | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [rates, setRates] = createSignal<Map<string, NpcShopItem> | null>(null);
  const { user } = useUserStore();
  const wallet = useWallet();

  // Сегодняшние цены скупщика: у пары предметов повышенный спрос
  const loadRates = () => {
    getNpcShop()
      .then((shop) => setRates(new Map(shop.map((it) => [it.item_id, it]))))
      .catch(() => setRates(null));
  };

  const load = () => {
    setError(null);
    setItems(null);
    getInventory(user().id)
      .then(setItems)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(() => {
    load();
    loadRates();
  });

  const sellPrice = (itemId: string, base: number) => {
    const r = rates()?.get(itemId);
    return r?.npc_sell_price ?? Math.max(1, Math.round(base * 0.3));
  };

  const sellMult = (itemId: string) => rates()?.get(itemId)?.npc_sell_mult ?? 1.0;

  const sellable = createMemo(() =>
    (items() ?? []).filter((i) => i.item_is_sellable_to_npc && !i.is_listed),
  );

  const confirmSell = async () => {
    const v = confirming();
    if (!v) return;
    setBusy(true);
    try {
      const r = await sellToNpc({ user_id: user().id, instance_id: v.id });
      toast(`«${v.item_name}» продан за ${fmt(r.sell_price_cr)} CR`);
      setConfirming(null);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Продажа не удалась', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <div class="card card-tight flex g10 mb12">
        <span class="ico" style={{ color: 'var(--gold)' }}>
          <IconCoins size={18} />
        </span>
        <div class="small muted" style={{ 'line-height': 1.45 }}>
          Скупщик принимает предметы ниже магазинной цены (~18–54% от базы в зависимости от спроса дня). Выгоднее продавать при повышенном спросе или другим игрокам на рынке.
        </div>
      </div>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show
          when={items()}
          fallback={
            <div class="tile-grid">
              {Array.from({ length: 4 }, () => (
                <div class="sk" style={{ height: '158px', 'border-radius': '16px' }} />
              ))}
            </div>
          }
        >
          <Show
            when={sellable().length > 0}
            fallback={
              <EmptyState
                icon={<IconCoins size={26} />}
                title="Нечего продать"
                note="Нет предметов, доступных скупщику. Лоты, выставленные на рынок, продать нельзя."
              />
            }
          >
            <div class="tile-grid">
              <For each={sellable()}>
                {(v) => {
                  const price = () => sellPrice(v.item_id, v.item_base_price);
                  const mult = () => sellMult(v.item_id);
                  return (
                    <button class={`tile ${rarityClass(v.item_rarity)}`} onClick={() => setConfirming(v)}>
                      <div class="tile-icon">
                        <ItemGlyph name={v.item_name} size={40} />
                        <Show when={mult() !== 1.0}>
                          <span
                            class="chip-tag"
                            style={{
                              position: 'absolute', top: '6px', right: '6px', 'font-size': '10px',
                              '--rc': mult() > 1 ? 'var(--green)' : 'var(--tx-3)',
                            }}
                          >
                            ×{mult().toString().replace('.', ',')}
                          </span>
                        </Show>
                      </div>
                      <div class="tile-name">{v.item_name}</div>
                      <div class="tile-meta">
                        <span class="chip-tag">{conditionLabel(v.condition)}</span>
                        <span class="num small" style={{ color: mult() > 1 ? 'var(--gold-2)' : 'var(--green)' }}>+{fmt(price())}</span>
                      </div>
                    </button>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      <Sheet open={!!confirming()} title="Продать скупщику" onClose={() => setConfirming(null)}>
        <Show when={confirming()} keyed>
          {(v) => {
            const price = sellPrice(v.item_id, v.item_base_price);
            const mult = sellMult(v.item_id);
            return (
              <div class={rarityClass(v.item_rarity)}>
                <div class="flex g12 mb12">
                  <div class="tile-icon" style={{ width: '56px', height: '56px', flex: 'none', 'border-radius': '13px' }}>
                    <ItemGlyph name={v.item_name} size={30} />
                  </div>
                  <div class="grow">
                    <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{v.item_name}</div>
                    <div class="small dim">{conditionLabel(v.condition)} · база {fmt(v.item_base_price)} CR</div>
                  </div>
                </div>
                <div class="row">
                  <span class="small dim grow">Скупщик предлагает</span>
                  <span class="num small amount-pos">+{fmt(price)} CR</span>
                </div>
                <div class="row">
                  <span class="small dim grow">Баланс после</span>
                  <span class="num small">{fmt(wallet.balance() + price)} CR</span>
                </div>
                <Button variant="success" block class="mt16" disabled={busy()} onClick={confirmSell}>
                  {busy() ? 'Продаём…' : `Продать за ${fmt(price)} CR`}
                </Button>
                <div class="small dim center mt8">
                  <IconInfo size={12} /> Продажа необратима — предмет уйдёт скупщику.
                </div>
              </div>
            );
          }}
        </Show>
      </Sheet>
    </div>
  );
}
