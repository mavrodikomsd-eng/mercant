import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, ProgressBar, Sheet } from '../components';
import { claimBusinessIncome, createBusiness, getBusinesses, sellBusiness, upgradeBusiness, type Business } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { IconFactory, IconPlus } from '../lib/icons';

const TYPE_NAMES: Record<string, string> = {
  shop: 'Магазин',
  warehouse: 'Склад',
  production: 'Производство',
  transport: 'Транспортная компания',
  tech: 'Технологическая компания',
  realty: 'Недвижимость',
  finance: 'Финансовая компания',
};

const MAX_BIZ_LEVEL = 15;

const BASE_COST: Record<string, number> = {
  shop: 4000,
  warehouse: 5000,
  production: 6500,
  finance: 9000,
};

const BIZ_OPTIONS = [
  { type: 'shop', name: 'Магазин', cost: 4000, note: '+70 CR/ч · окупаемость ~57 ч' },
  { type: 'production', name: 'Производство', cost: 6500, note: '+105 CR/ч · окупаемость ~62 ч' },
  { type: 'finance', name: 'Финансовая фирма', cost: 9000, note: '+140 CR/ч · окупаемость ~64 ч' },
];

const upgradeCostForLevel = (kind: string, lvl: number) =>
  Math.max(500, Math.round((BASE_COST[kind] ?? 4000) * 0.65 * lvl));

const upgradeCost = (b: Business) => upgradeCostForLevel(b.type, b.level);

const sellRefundEstimate = (b: Business) => {
  const base = BASE_COST[b.type] ?? 4000;
  let ups = 0;
  for (let l = 1; l < Math.min(b.level, MAX_BIZ_LEVEL); l++) {
    ups += upgradeCostForLevel(b.type, l);
  }
  return Math.round(base * 0.5) + Math.round(ups * 0.35) + Math.max(0, b.accumulated_income);
};

export default function Businesses() {
  const [businesses, setBusinesses] = createSignal<Business[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [openNew, setOpenNew] = createSignal(false);
  const [newName, setNewName] = createSignal('');
  const [newType, setNewType] = createSignal('shop');
  const [sellingBiz, setSellingBiz] = createSignal<Business | null>(null);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setBusinesses(null);
    getBusinesses(user().id)
      .then(setBusinesses)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const claim = async (b: Business) => {
    setBusy(true);
    try {
      const r = await claimBusinessIncome(b.id, user().id);
      toast(`Получено ${fmt(b.accumulated_income)} CR с «${b.name}»`);
      load();
      wallet.refresh();
      void r;
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось востребовать доход', 'err');
    }
    setBusy(false);
  };

  const upgrade = async (b: Business) => {
    if (b.level >= MAX_BIZ_LEVEL) {
      return toast(`Достигнут максимальный уровень (${MAX_BIZ_LEVEL})`, 'err');
    }
    const cost = upgradeCost(b);
    if (cost > wallet.balance()) return toast(`Нужно ${fmt(cost)} CR — недостаточно`, 'err');
    setBusy(true);
    try {
      await upgradeBusiness(b.id, {
        business_id: b.id,
        owner_id: user().id,
        upgrade_type: 'level',
        cost,
        effect: {},
      });
      toast(`«${b.name}» улучшен до уровня ${b.level + 1}`);
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Улучшение не удалось', 'err');
    }
    setBusy(false);
  };

  const buyNew = async () => {
    const opt = BIZ_OPTIONS.find((o) => o.type === newType())!;
    const name = newName().trim() || `${opt.name} «Новый»`;
    if (opt.cost > wallet.balance()) {
      toast(`Нужно ${fmt(opt.cost)} CR — недостаточно`, 'err');
      return;
    }
    setBusy(true);
    try {
      await createBusiness({ owner_id: user().id, type: opt.type, name, cost: opt.cost });
      toast(`«${name}» построен`);
      setOpenNew(false);
      setNewName('');
      load();
      wallet.refresh();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось построить', 'err');
    }
    setBusy(false);
  };

  const confirmSell = async () => {
    const b = sellingBiz();
    if (!b) return;
    setBusy(true);
    try {
      const r = await sellBusiness(b.id);
      toast(`«${b.name}» продан за ${fmt(r.refund_cr)} CR`, 'ok');
      setSellingBiz(null);
      wallet.set(r.balance_after);
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось продать предприятие', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <div class="flex between mb8">
        <span class="small dim">Лимит слотов</span>
        <span class="num small" style={{ color: (businesses()?.length ?? 0) >= 4 ? 'var(--red)' : 'var(--gold-2)' }}>
          {businesses() ? `${businesses()!.length} / 4` : '…'}
        </span>
      </div>
      <Button
        variant="primary"
        block
        icon={<IconPlus size={16} />}
        disabled={(businesses()?.length ?? 0) >= 4}
        onClick={() => setOpenNew(true)}
      >
        {(businesses()?.length ?? 0) >= 4 ? 'Достигнут лимит (4 / 4)' : 'Построить предприятие'}
      </Button>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={businesses()} fallback={<div style={{ display: 'grid', gap: '10px' }} class="mt12">{Array.from({ length: 3 }, () => <div class="sk" style={{ height: '190px', 'border-radius': '16px' }} />)}</div>}>
          <Show
            when={businesses()!.length > 0}
            fallback={
              <EmptyState
                icon={<IconFactory size={26} />}
                title="Предприятий нет"
                note="Постройте первое предприятие — оно будет приносить пассивный доход каждые интервалы."
              />
            }
          >
            <div style={{ display: 'grid', gap: '10px' }} class="mt12">
              <For each={businesses()!}>
                {(b) => {
                  const fill = () => Math.min(100, (b.accumulated_income / Math.max(1, b.max_accumulated_income)) * 100);
                  const net = () => b.income_per_interval - b.expenses_per_interval;
                  return (
                    <div class="card card-tight">
                      <div class="flex between mb8">
                        <div class="flex g10" style={{ 'min-width': 0 }}>
                          <span class="ico"><IconFactory size={18} /></span>
                          <div style={{ 'min-width': 0 }}>
                            <div class="ellip" style={{ 'font-weight': 700, 'font-size': '14px' }}>{b.name}</div>
                            <div class="small dim">{TYPE_NAMES[b.type] ?? b.type} · уровень {b.level}</div>
                          </div>
                        </div>
                        <span class="chip-tag" style={{ '--rc': net() > 0 ? 'var(--green)' : 'var(--red)' }}>
                          {net() > 0 ? `+${fmt(net())} CR/ч` : `${fmt(net())} CR/ч`}
                        </span>
                      </div>

                      <div class="flex between small dim mb8">
                        <span>Накоплено</span>
                        <span class="num">{fmt(b.accumulated_income)} / {fmt(b.max_accumulated_income)} CR</span>
                      </div>
                      <ProgressBar value={fill()} large />
                      <div class="flex between small dim mt8">
                        <span>Доход {fmt(b.income_per_interval)} · Расход {fmt(b.expenses_per_interval)} · КПД {b.efficiency}%</span>
                      </div>

                      <div class="flex g8 mt12">
                        <Button
                          variant="primary"
                          class="grow"
                          claim={b.accumulated_income > 0}
                          disabled={busy() || b.accumulated_income <= 0}
                          onClick={() => claim(b)}
                        >
                          {b.accumulated_income > 0 ? `Востребовать ${fmt(b.accumulated_income)} CR` : 'Копим доход…'}
                        </Button>
                        <Button variant="soft" disabled={busy() || b.level >= MAX_BIZ_LEVEL} onClick={() => upgrade(b)}>
                          {b.level >= MAX_BIZ_LEVEL ? 'Макс. ур.' : `Улучшить (${fmt(upgradeCost(b))})`}
                        </Button>
                        <Button variant="danger" disabled={busy()} onClick={() => setSellingBiz(b)}>
                          Продать
                        </Button>
                      </div>
                    </div>
                  );
                }}
              </For>
            </div>
          </Show>
        </Show>
      </Show>

      {/* Новое предприятие */}
      <Sheet open={openNew()} title="Новое предприятие" onClose={() => setOpenNew(false)}>
        <For each={BIZ_OPTIONS}>
          {(o) => (
            <button
              class="qa"
              classList={{ on: newType() === o.type }}
              style={{ width: '100%', 'margin-bottom': '8px', 'text-align': 'left' }}
              onClick={() => setNewType(o.type)}
            >
              <span class="ico"><IconFactory size={18} /></span>
              <span class="grow">
                <span style={{ display: 'block', 'font-weight': 700, 'font-size': '13.5px' }}>{o.name}</span>
                <span class="small dim">{o.note}</span>
              </span>
              <span class="num small nowrap" style={{ color: 'var(--gold-2)' }}>{fmt(o.cost)} CR</span>
            </button>
          )}
        </For>
        <label class="label">Название</label>
        <input
          class="input"
          placeholder={`Например, «${BIZ_OPTIONS.find((o) => o.type === newType())!.name} „Восход"»`}
          value={newName()}
          onInput={(e) => setNewName(e.currentTarget.value)}
        />
        <Button variant="primary" block class="mt16" disabled={busy()} onClick={buyNew}>
          {busy() ? 'Строим…' : 'Построить'}
        </Button>
        <div class="small dim center mt8">
          Доход приходит каждый час игры и копится до лимита — вовремя забирайте.
        </div>
      </Sheet>

      {/* Продажа предприятия */}
      <Sheet open={!!sellingBiz()} title="Продать предприятие" onClose={() => setSellingBiz(null)}>
        <Show when={sellingBiz()} keyed>
          {(b) => (
            <>
              <div class="small muted mb12" style={{ 'line-height': 1.45 }}>
                Предприятие «{b.name}» (ур. {b.level}) будет закрыто. Вернётся 50% базовой стоимости, 35% вложений в улучшения и весь невыведенный доход.
              </div>
              <div class="row">
                <span class="small dim grow">Вернётся на баланс</span>
                <span class="num amount-pos">+{fmt(sellRefundEstimate(b))} CR</span>
              </div>
              <Button variant="danger" block class="mt16" disabled={busy()} onClick={confirmSell}>
                {busy() ? 'Продаём…' : `Продать за ${fmt(sellRefundEstimate(b))} CR`}
              </Button>
            </>
          )}
        </Show>
      </Sheet>
    </div>
  );
}
