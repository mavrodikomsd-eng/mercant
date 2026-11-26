import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, ErrorState, ItemGlyph, Section, Sheet } from '../components';
import { buyCaseKey, getCases, openCase, type CasesOverview, type OpenCaseResult } from '../lib/api';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt, timeAgo } from '../lib/format';
import { rarityClass, rarityLabel } from '../lib/rarity';
import { IconBox, IconSparkle } from '../lib/icons';

export default function Cases() {
  const [data, setData] = createSignal<CasesOverview | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [won, setWon] = createSignal<OpenCaseResult | null>(null);
  const wallet = useWallet();

  const load = () => {
    setError(null);
    getCases()
      .then(setData)
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить кейсы'));
  };

  onMount(load);

  const buyKey = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      const r = await buyCaseKey(1);
      wallet.set(r.balance_after);
      toast('Ключ куплен!', 'ok');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось купить ключ', 'err');
    }
    setBusy(false);
  };

  const open = async (code: string, useKey: boolean) => {
    if (busy()) return;
    setBusy(true);
    try {
      const r = await openCase(code, useKey);
      wallet.set(r.balance_after);
      setWon(r);
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось открыть кейс', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <Card hero class="mb12 flex between g10">
        <div>
          <div style={{ 'font-weight': 700, 'font-size': '15px' }}>Ключи от кейсов</div>
          <div class="small dim">
            У тебя: <b style={{ color: 'var(--gold)' }}>{data()?.keys ?? 0}</b> шт. · падают за контракты NPC
          </div>
        </div>
        <Button variant="soft" size="sm" disabled={busy()} onClick={buyKey}>
          +1 ключ ({fmt(data()?.key_price_cr ?? 1500)} CR)
        </Button>
      </Card>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={data()} fallback={<div class="sk" style={{ height: '240px', 'border-radius': '16px' }} />}>
          {(d) => (
            <>
              <Section title="Доступные кейсы">
                <div style={{ display: 'grid', gap: '10px' }}>
                  <For each={d().cases}>
                    {(c) => (
                      <Card hero>
                        <div class="flex between g10 mb8">
                          <div class="flex g10" style={{ 'min-width': 0 }}>
                            <span class="ico" style={{ color: 'var(--gold)' }}>
                              <IconBox size={22} />
                            </span>
                            <div style={{ 'min-width': 0 }}>
                              <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>{c.name}</div>
                              <div class="small dim">Мин. редкость: {rarityLabel(c.min_rarity)}</div>
                            </div>
                          </div>
                        </div>
                        <div class="small muted mb12" style={{ 'line-height': 1.45 }}>
                          {c.description}
                        </div>
                        <div class="flex g8">
                          <Button variant="primary" class="grow" disabled={busy()} onClick={() => open(c.code, false)}>
                            Открыть за {fmt(c.price_cr)} CR
                          </Button>
                          <Button
                            variant="soft"
                            class="grow"
                            disabled={busy() || d().keys < c.key_cost}
                            onClick={() => open(c.code, true)}
                          >
                            За {c.key_cost} кл.
                          </Button>
                        </div>
                      </Card>
                    )}
                  </For>
                </div>
              </Section>

              <Section title="Последние открытия">
                <Show
                  when={d().recent.length > 0}
                  fallback={<EmptyState icon={<IconSparkle size={22} />} title="Пока не открывал" note="Открой первый кейс выше — предмет сразу попадёт в инвентарь." />}
                >
                  <Card class="card-tight">
                    <For each={d().recent}>
                      {(r) => (
                        <div class="row">
                          <span class="tile-icon" style={{ width: '36px', height: '36px', flex: 'none' }}>
                            <ItemGlyph name={r.item_name} size={22} />
                          </span>
                          <div class="grow" style={{ 'min-width': 0 }}>
                            <div class="ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>{r.item_name}</div>
                            <div class="small dim">{rarityLabel(r.rarity)} · {timeAgo(r.created_at)}</div>
                          </div>
                        </div>
                      )}
                    </For>
                  </Card>
                </Show>
              </Section>
            </>
          )}
        </Show>
      </Show>

      <Sheet open={!!won()} title="Награда из кейса!" onClose={() => setWon(null)}>
        <Show when={won()} keyed>
          {(r) => (
            <div class={`center ${rarityClass(r.rarity)}`}>
              <div class="tile-icon" style={{ width: '80px', height: '80px', margin: '0 auto 12px', 'border-radius': '18px' }}>
                <ItemGlyph name={r.item_name} size={46} />
              </div>
              <div style={{ 'font-weight': 800, 'font-size': '17px' }}>{r.item_name}</div>
              <div class="flex g8 mt8" style={{ 'justify-content': 'center' }}>
                <span class="chip-tag">{rarityLabel(r.rarity)}</span>
                <Show when={r.is_limited}>
                  <span class="chip-tag" style={{ '--rc': 'var(--gold)' }}>Лимит</span>
                </Show>
              </div>
              <div class="small dim mt10">Предмет уже добавлен в твой инвентарь.</div>
              <Button variant="primary" block class="mt16" onClick={() => setWon(null)}>
                Забрать
              </Button>
            </div>
          )}
        </Show>
      </Sheet>
    </div>
  );
}
