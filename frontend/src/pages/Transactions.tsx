import { createSignal, For, onMount, Show } from 'solid-js';
import { Card, EmptyState, ErrorState } from '../components';
import { getTransactions, type TransactionRow } from '../lib/api';
import { fmt, fmtSigned, timeAgo } from '../lib/format';
import { IconCoins } from '../lib/icons';

export default function Transactions() {
  const [rows, setRows] = createSignal<TransactionRow[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  const load = () => {
    setError(null);
    setRows(null);
    getTransactions(60)
      .then(setRows)
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить операции'));
  };

  onMount(load);

  return (
    <div class="page">
      <div class="small dim mb12">Последние 60 операций по твоему счёту CR.</div>
      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show
          when={rows()}
          fallback={
            <div style={{ display: 'grid', gap: '8px' }}>
              {Array.from({ length: 5 }, () => (
                <div class="sk" style={{ height: '60px', 'border-radius': '14px' }} />
              ))}
            </div>
          }
        >
          <Show
            when={rows()!.length > 0}
            fallback={
              <EmptyState
                icon={<IconCoins size={26} />}
                title="Операций пока нет"
                note="Здесь будут отображаться все переводы, покупки, продажи и начисления."
              />
            }
          >
            <Card class="card-tight">
              <For each={rows()!}>
                {(r) => (
                  <div class="row">
                    <div class="grow" style={{ 'min-width': 0 }}>
                      <div style={{ 'font-weight': 600, 'font-size': '13.5px' }}>
                        {r.description || r.type}
                      </div>
                      <div class="small dim">
                        {timeAgo(r.created_at)} · баланс {fmt(r.balance_after)} CR
                      </div>
                    </div>
                    <span
                      class="num nowrap"
                      style={{
                        'font-weight': 700,
                        'font-size': '13.5px',
                        color: r.amount > 0 ? 'var(--green)' : r.amount < 0 ? 'var(--red)' : 'var(--tx-2)',
                      }}
                    >
                      {fmtSigned(r.amount)} CR
                    </span>
                  </div>
                )}
              </For>
            </Card>
          </Show>
        </Show>
      </Show>
    </div>
  );
}
