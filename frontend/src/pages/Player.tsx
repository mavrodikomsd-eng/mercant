import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, ErrorState, ItemTile, ProgressBar, Sheet } from '../components';
import { ItemGlyph } from '../components/ItemGlyph';
import {
  createTrade,
  getInventory,
  getPlayer,
  type InventoryItem,
  type PlayerProfile,
} from '../lib/api';
import { fmt, fmtHours, initials } from '../lib/format';
import { go } from '../lib/nav';
import { rarityLabel } from '../lib/rarity';
import { useUserStore } from '../stores/user';
import { toast } from '../stores/toast';
import { IconSwap } from '../lib/icons';

/** Публичный профиль игрока — открывается из топа, поиска игроков или обменов. */
export default function Player() {
  const username = () => decodeURIComponent(window.location.pathname.split('/').pop() ?? '');
  const { user } = useUserStore();
  const [p, setP] = createSignal<PlayerProfile | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  // Предложение обмена прямо со страницы игрока
  const [tradeOpen, setTradeOpen] = createSignal(false);
  const [myInv, setMyInv] = createSignal<InventoryItem[]>([]);
  const [mySelected, setMySelected] = createSignal<string[]>([]);
  const [theirSelected, setTheirSelected] = createSignal<string[]>([]);
  const [myCr, setMyCr] = createSignal('');
  const [theirCr, setTheirCr] = createSignal('');
  const [sending, setSending] = createSignal(false);

  const load = () => {
    setError(null);
    setP(null);
    getPlayer(username())
      .then(setP)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const openTrade = () => {
    setMySelected([]);
    setTheirSelected([]);
    setMyCr('');
    setTheirCr('');
    setTradeOpen(true);
    getInventory(user().id)
      .then((list) => setMyInv(list.filter((i) => !i.is_listed)))
      .catch(() => setMyInv([]));
  };

  const toggleId = (list: string[], setList: (v: string[]) => void, id: string) => {
    setList(list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);
  };

  const submitTrade = async () => {
    const profile = p();
    if (!profile || sending()) return;
    const crInit = Math.max(0, parseInt(myCr(), 10) || 0);
    const crPart = Math.max(0, parseInt(theirCr(), 10) || 0);
    if (crInit === 0 && crPart === 0 && mySelected().length === 0 && theirSelected().length === 0) {
      return toast('Выбери хотя бы один предмет или сумму CR', 'err');
    }
    setSending(true);
    try {
      await createTrade({
        initiator_id: user().id,
        partner_id: profile.user_id,
        cr_from_initiator: crInit,
        cr_from_partner: crPart,
        item_instance_ids_from_initiator: mySelected(),
        item_instance_ids_from_partner: theirSelected(),
      });
      toast('Предложение обмена отправлено!', 'ok');
      setTradeOpen(false);
      go('/trades');
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось отправить обмен', 'err');
    }
    setSending(false);
  };

  const xpPct = () => Math.min(100, Math.round(((p()?.xp ?? 0) / Math.max(1, p()?.xp_to_next ?? 1)) * 100));
  const memberSince = () => {
    const d = new Date(p()?.member_since ?? '');
    return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' });
  };

  return (
    <div class="page">
      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={p()} fallback={<div class="sk" style={{ height: '220px', 'border-radius': '18px' }} />}>
          <Card hero class="pop">
            <div class="flex g12">
              <div class="avatar" style={{ width: '56px', height: '56px', 'font-size': '20px', flex: 'none' }}>
                {initials(p()!.username)}
              </div>
              <div class="grow" style={{ 'min-width': 0 }}>
                <div style={{ 'font-weight': 700, 'font-size': '17px' }} class="ellip">
                  {p()!.username}
                  <Show when={p()!.is_premium}>
                    <span class="chip-tag" style={{ '--rc': 'var(--gold)', 'margin-left': '8px', 'vertical-align': 'middle' }}>Premium</span>
                  </Show>
                </div>
                <div class="small dim">
                  Уровень {p()!.level} · {fmt(p()!.xp)} / {fmt(p()!.xp_to_next)} XP
                </div>
              </div>
            </div>
            <div class="mt12">
              <ProgressBar value={xpPct()} large />
            </div>
            <div class="flex g16 mt12">
              <div class="stat">
                <div class="stat-v">{fmt(p()!.rep)}</div>
                <div class="stat-l">репутация</div>
              </div>
              <div class="stat">
                <div class="stat-v">{fmtHours(p()!.hours_in_game)}</div>
                <div class="stat-l">в игре</div>
              </div>
              <div class="stat">
                <div class="stat-v" style={{ color: 'var(--gold-2)' }}>{fmt(p()!.cr)}</div>
                <div class="stat-l">CR</div>
              </div>
            </div>
            <div class="small dim mt8">В игре с {memberSince()}</div>
            <Show when={p()!.user_id !== user().id}>
              <Button variant="primary" block class="mt12" icon={<IconSwap size={16} />} onClick={openTrade}>
                Предложить обмен
              </Button>
            </Show>
          </Card>

          <div class="sec">
            <h2>Витрина</h2>
          </div>
          <Show
            when={p()!.showcase}
            fallback={
              <Card class="card-tight">
                <div class="small dim center" style={{ padding: '10px' }}>
                  Игрок пока не выставил предмет
                </div>
              </Card>
            }
          >
            <Card class="card-tight flex g10">
              <span class="tile-icon" style={{ width: '60px', height: '60px', flex: 'none' }}>
                <ItemGlyph name={p()!.showcase!.name} size={36} />
              </span>
              <div class="grow" style={{ 'min-width': 0 }}>
                <div class="ellip" style={{ 'font-weight': 700, 'font-size': '14px' }}>{p()!.showcase!.name}</div>
                <div class="small dim">{rarityLabel(p()!.showcase!.rarity)}</div>
              </div>
            </Card>
          </Show>

          <div class="sec">
            <h2>Инвентарь</h2>
            <span class="small dim">{p()!.inventory.length} предм.</span>
          </div>
          <Show
            when={p()!.inventory.length > 0}
            fallback={
              <Card class="card-tight">
                <div class="small dim center" style={{ padding: '10px' }}>
                  Свободных предметов пока нет
                </div>
              </Card>
            }
          >
            <div class="tile-grid">
              <For each={p()!.inventory}>
                {(it) => (
                  <ItemTile
                    name={it.name}
                    rarity={it.rarity}
                    note={it.condition}
                    onClick={() => p()!.user_id !== user().id && openTrade()}
                  />
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      <Sheet open={tradeOpen()} title={`Обмен с ${p()?.username ?? ''}`} onClose={() => setTradeOpen(false)}>
        <div class="sheet-grid">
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
            <Show
              when={(p()?.inventory.length ?? 0) > 0}
              fallback={<div class="small dim mt8">У игрока нет свободных предметов</div>}
            >
              <div class="chips-wrap mt8">
                <For each={p()!.inventory}>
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

          <Button variant="primary" block disabled={sending()} onClick={submitTrade}>
            {sending() ? 'Отправляем…' : 'Отправить предложение'}
          </Button>
        </div>
      </Sheet>
    </div>
  );
}
