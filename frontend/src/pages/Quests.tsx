import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, ProgressBar } from '../components';
import { claimQuestReward, getActiveQuests, type Quest } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt, timeLeft } from '../lib/format';
import { IconCheck, IconClock, IconTarget } from '../lib/icons';

const TYPE_LABEL: Record<string, string> = {
  daily: 'Ежедневное',
  weekly: 'Еженедельное',
  event: 'Событийное',
};

export default function Quests() {
  const [quests, setQuests] = createSignal<Quest[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setQuests(null);
    getActiveQuests()
      .then(setQuests)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const claim = async (q: Quest) => {
    setBusy(true);
    try {
      const r = await claimQuestReward(q.id, user().id);
      toast(`Награда: ${fmt(r.cr)} CR и ${fmt(r.xp)} XP`);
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
        <Show when={quests()} fallback={<div style={{ display: 'grid', gap: '10px' }}>{Array.from({ length: 3 }, () => <div class="sk" style={{ height: '140px', 'border-radius': '16px' }} />)}</div>}>
          <Show
            when={quests()!.length > 0}
            fallback={<EmptyState icon={<IconTarget size={26} />} title="Заданий нет" note="Новые задания появляются регулярно. Следите за новостями в канале MERCANT." />}
          >
            <div style={{ display: 'grid', gap: '10px' }}>
              <For each={quests()!}>
                {(q) => {
                  const progress = () => Math.min(q.progress ?? 0, q.target_value);
                  const done = () => (q.progress ?? 0) >= q.target_value;
                  const claimed = () => q.claimed ?? false;
                  return (
                    <div class="card card-tight">
                      <div class="flex between g8 mb8">
                        <div class="flex g10" style={{ 'min-width': 0 }}>
                          <span class="ico" style={done() && !claimed() ? { color: 'var(--gold)' } : undefined}>
                            <IconTarget size={18} />
                          </span>
                          <div style={{ 'min-width': 0 }}>
                            <div class="ellip" style={{ 'font-weight': 700, 'font-size': '14px' }}>{q.title}</div>
                            <div class="small dim">{TYPE_LABEL[q.type] ?? q.type}</div>
                          </div>
                        </div>
                        <span class="chip-tag" style={{ '--rc': 'var(--gold)' }}>
                          {fmt(q.reward_cr)} CR
                        </span>
                      </div>
                      <div class="small dim mb8" style={{ 'line-height': 1.4 }}>{q.description}</div>
                      <ProgressBar value={(progress() / q.target_value) * 100} variant={done() ? 'gold' : 'plain'} />
                      <div class="flex between mt8">
                        <span class="small dim">
                          {progress()} / {q.target_value} · {fmt(q.reward_xp)} XP
                        </span>
                        <span class="small dim flex g6">
                          <IconClock size={12} /> {timeLeft(q.ends_at)}
                        </span>
                      </div>
                      <Show when={done() && !claimed()}>
                        <Button variant="primary" block class="mt12" claim disabled={busy()} onClick={() => claim(q)}>
                          Получить награду
                        </Button>
                      </Show>
                      <Show when={claimed()}>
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
    </div>
  );
}
