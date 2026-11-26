import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, Ring, Sheet } from '../components';
import { claimCollectionReward, getCollectionItems, getCollectionsWithProgress, type CollectionItemDetail, type CollectionWithProgress } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { ItemGlyph } from '../components';
import { rarityClass } from '../lib/rarity';
import { IconCheck, IconVault } from '../lib/icons';

export default function Collections() {
  const [collections, setCollections] = createSignal<CollectionWithProgress[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [openId, setOpenId] = createSignal<string | null>(null);
  const [items, setItems] = createSignal<CollectionItemDetail[] | null>(null);
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setCollections(null);
    getCollectionsWithProgress(user().id)
      .then(setCollections)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const openCollection = async (c: CollectionWithProgress) => {
    setOpenId(c.id);
    setItems(null);
    try {
      setItems(await getCollectionItems(c.id, user().id));
    } catch {
      setItems([]);
    }
  };

  const claim = async (c: CollectionWithProgress) => {
    setBusy(true);
    try {
      const reward = await claimCollectionReward(c.id, user().id);
      toast(`Награда: ${fmt(reward.cr)} CR и ${fmt(reward.xp)} XP${reward.special ? `, ${reward.special}` : ''}`);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось получить награду', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={collections()} fallback={<div style={{ display: 'grid', gap: '10px' }}>{Array.from({ length: 3 }, () => <div class="sk" style={{ height: '130px', 'border-radius': '16px' }} />)}</div>}>
          <Show
            when={collections()!.length > 0}
            fallback={<EmptyState icon={<IconVault size={26} />} title="Коллекций нет" note="Собирайте предметы, чтобы заполнять коллекции и получать награды." />}
          >
            <div style={{ display: 'grid', gap: '10px' }}>
              <For each={collections()!}>
                {(c) => {
                  const pct = () => (c.items_total > 0 ? Math.round((c.items_collected / c.items_total) * 100) : 0);
                  const ready = () => c.is_completed && !c.reward_claimed;
                  return (
                    <div class={`card card-tight ${ready() ? 'r-legendary' : ''}`} style={ready() ? { 'border-color': 'rgba(210,172,110,.35)' } : undefined}>
                      <button class="flex between g12 w100" style={{ background: 'none', border: 0, padding: 0, cursor: 'pointer', color: 'inherit', 'text-align': 'left' }} onClick={() => openCollection(c)}>
                        <div class="grow" style={{ 'min-width': 0 }}>
                          <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>{c.name}</div>
                          <div class="small dim" style={{ 'line-height': 1.4 }}>{c.description}</div>
                          <div class="small dim mt6">
                            Награда: <span class="num" style={{ color: 'var(--gold-2)' }}>{fmt(c.reward_cr)} CR</span> · {fmt(c.reward_xp)} XP
                            <Show when={c.reward_special}> · {c.reward_special}</Show>
                          </div>
                        </div>
                        <div style={{ position: 'relative', display: 'grid', 'place-items': 'center', flex: 'none' }}>
                          <Ring value={pct()} size={54} stroke={4.5} class={ready() ? 'r-legendary' : undefined} />
                          <span class="num" style={{ 'font-size': '12px', position: 'absolute' }}>{pct()}%</span>
                        </div>
                      </button>
                      <Show when={ready()}>
                        <Button variant="primary" block class="mt12" claim disabled={busy()} onClick={() => claim(c)}>
                          Получить награду
                        </Button>
                      </Show>
                      <Show when={c.reward_claimed}>
                        <div class="small center mt8" style={{ color: 'var(--green)' }}>
                          <IconCheck size={13} /> Награда получена
                        </div>
                      </Show>
                    </div>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      {/* Состав коллекции */}
      <Sheet open={!!openId()} title="Состав коллекции" onClose={() => setOpenId(null)}>
        <Show
          when={items()}
          fallback={<div class="sk" style={{ height: '200px', 'border-radius': '14px' }} />}
        >
          <div class="tile-grid">
            <For each={items()!}>
              {(it) => {
                const owned = () => it.instance_id != null;
                return (
                  <div class={`tile ${rarityClass(it.rarity)}`} style={{ cursor: 'default', opacity: owned() ? 1 : 0.45 }} onClick={undefined}>
                    <div class="tile-icon" style={{ filter: owned() ? undefined : 'grayscale(1)' }}>
                      <ItemGlyph name={it.name} size={40} />
                    </div>
                    <div class="tile-name">{it.name}</div>
                    <div class="tile-meta">
                      <span class="chip-tag">{owned() ? 'Есть' : 'Нет'}</span>
                      <span class="small dim">{it.is_required ? '' : 'бонус'}</span>
                    </div>
                  </div>
                );
              }}
            </For>
          </div>
          <div class="small dim center mt12">Соберите все обязательные предметы, чтобы закрыть коллекцию.</div>
        </Show>
      </Sheet>
    </div>
  );
}
