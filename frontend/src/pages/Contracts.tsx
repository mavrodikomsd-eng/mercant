import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, ErrorState, ItemGlyph } from '../components';
import { fulfillContract, getContracts, type ContractView } from '../lib/api';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt, timeLeft } from '../lib/format';
import { rarityLabel } from '../lib/rarity';
import { IconCheck, IconTarget } from '../lib/icons';

export default function Contracts() {
  const [list, setList] = createSignal<ContractView[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busyId, setBusyId] = createSignal<string | null>(null);
  const wallet = useWallet();

  const load = () => {
    setError(null);
    getContracts()
      .then(setList)
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить контракты'));
  };

  onMount(load);

  const fulfill = async (c: ContractView) => {
    if (busyId()) return;
    setBusyId(c.id);
    try {
      const r = await fulfillContract(c.id);
      wallet.set(r.balance_after);
      toast(`Контракт выполнен: +${fmt(r.reward_cr)} CR, +${r.reward_xp} XP и +${r.reward_keys} ключ!`, 'ok');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не получилось сдать контракт', 'err');
    }
    setBusyId(null);
  };

  return (
    <div class="page">
      <Card tight class="mb12">
        <div style={{ 'font-weight': 700, 'font-size': '14px' }}>Заказы от скупщиков и штаба</div>
        <div class="small dim" style={{ 'line-height': 1.45 }}>
          Сдавай нужные предметы по контрактам — получай +45% к базовой цене, опыт и ключи от кейсов. Заблокированные замком предметы не расходуются.
        </div>
      </Card>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={list()} fallback={<div class="sk" style={{ height: '240px', 'border-radius': '16px' }} />}>
          <Show
            when={list()!.length > 0}
            fallback={<EmptyState icon={<IconTarget size={24} />} title="Нет активных контрактов" note="Загляни чуть позже — появятся новые заказы." />}
          >
            <div style={{ display: 'grid', gap: '10px' }}>
              <For each={list()!}>
                {(c) => {
                  const ready = () => !c.completed && c.owned_qty >= c.required_qty;
                  return (
                    <Card hero>
                      <div class="flex between g8 mb8">
                        <span class="chip-tag">{c.npc_name}</span>
                        <span class="small dim">осталось {timeLeft(c.expires_at)}</span>
                      </div>
                      <div class="flex g10 mb10">
                        <span class="tile-icon" style={{ width: '48px', height: '48px', flex: 'none' }}>
                          <ItemGlyph name={c.required_item_name} size={28} />
                        </span>
                        <div class="grow" style={{ 'min-width': 0 }}>
                          <div style={{ 'font-weight': 700, 'font-size': '14px' }}>{c.title}</div>
                          <div class="small dim">
                            {rarityLabel(c.required_item_rarity)} · у тебя {c.owned_qty} / {c.required_qty} шт.
                          </div>
                        </div>
                      </div>
                      <div class="flex between g8">
                        <div class="small" style={{ color: 'var(--gold-2)', 'font-weight': 650 }}>
                          +{fmt(c.reward_cr)} CR · +{c.reward_xp} XP · +{c.reward_keys} ключ
                        </div>
                        <Show
                          when={!c.completed}
                          fallback={
                            <span class="chip-tag" style={{ '--rc': 'var(--green)' }}>
                              <IconCheck size={12} /> Выполнено
                            </span>
                          }
                        >
                          <Button
                            variant={ready() ? 'primary' : 'soft'}
                            size="sm"
                            disabled={!ready() || busyId() === c.id}
                            onClick={() => fulfill(c)}
                          >
                            {busyId() === c.id ? 'Сдаём…' : ready() ? 'Сдать заказ' : 'Не хватает'}
                          </Button>
                        </Show>
                      </div>
                    </Card>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>
    </div>
  );
}
