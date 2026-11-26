import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, ItemGlyph, Sheet } from '../components';
import { buyFromNpc, getNpcShop, type NpcShopItem } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { rarityClass, rarityLabel } from '../lib/rarity';
import { IconBag } from '../lib/icons';

export default function NpcShop() {
  const [items, setItems] = createSignal<NpcShopItem[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [confirming, setConfirming] = createSignal<NpcShopItem | null>(null);
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setItems(null);
    getNpcShop()
      .then(setItems)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const confirmBuy = async () => {
    const it = confirming();
    if (!it) return;
    if (it.price_cr > wallet.balance()) {
      toast('Недостаточно CR на балансе', 'err');
      setConfirming(null);
      return;
    }
    setBusy(true);
    try {
      const r = await buyFromNpc({ user_id: user().id, item_id: it.item_id });
      toast(`«${it.name}» куплен за ${fmt(r.price_cr)} CR`);
      setConfirming(null);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Покупка не удалась', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <div class="card card-tight flex g10 mb12">
        <span class="ico" style={{ color: 'var(--gold)' }}>
          <IconBag size={18} />
        </span>
        <div class="small muted" style={{ 'line-height': 1.45 }}>
          Постоянный ассортимент по базовым ценам. Редкие предметы появляются ограниченными партиями.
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
            when={items()!.length > 0}
            fallback={<EmptyState icon={<IconBag size={26} />} title="Товаров нет" note="В магазине пока пусто. Загляните позже." />}
          >
            <div class="tile-grid">
              <For each={items()!}>
                {(it) => {
                  return (
                    <button class={`tile ${rarityClass(it.rarity)}`} onClick={() => setConfirming(it)}>
                      <div class="tile-icon">
                        <ItemGlyph name={it.name} size={40} />
                      </div>
                      <div class="tile-name">{it.name}</div>
                      <div class="tile-meta">
                        <span class="chip-tag">{rarityLabel(it.rarity)}</span>
                        <span class="num small dim">{it.stock != null ? `×${it.stock}` : ''}</span>
                      </div>
                      <div class="num" style={{ 'font-size': '13px', color: 'var(--gold-2)', 'font-weight': 600 }}>
                        {fmt(it.price_cr)} CR
                      </div>
                    </button>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      <Sheet open={!!confirming()} title="Покупка" onClose={() => setConfirming(null)}>
        <Show when={confirming()} keyed>
          {(it) => {
            return (
              <div class={rarityClass(it.rarity)}>
                <div class="flex g12 mb12">
                  <div class="tile-icon" style={{ width: '56px', height: '56px', flex: 'none', 'border-radius': '13px' }}>
                    <ItemGlyph name={it.name} size={30} />
                  </div>
                  <div class="grow">
                    <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{it.name}</div>
                    <div class="small dim" style={{ 'line-height': 1.4 }}>{it.description}</div>
                  </div>
                </div>
                <div class="row">
                  <span class="small dim grow">Цена</span>
                  <span class="num small">{fmt(it.price_cr)} CR</span>
                </div>
                <div class="row">
                  <span class="small dim grow">Ваш баланс</span>
                  <span class="num small">{fmt(wallet.balance())} CR</span>
                </div>
                <div class="row">
                  <span class="small dim grow">Останется</span>
                  <span class="num small">{fmt(Math.max(0, wallet.balance() - it.price_cr))} CR</span>
                </div>
                <Button variant="primary" block class="mt16" disabled={busy()} onClick={confirmBuy}>
                  {busy() ? 'Покупаем…' : `Купить за ${fmt(it.price_cr)} CR`}
                </Button>
              </div>
            );
          }}
        </Show>
      </Sheet>
    </div>
  );
}
