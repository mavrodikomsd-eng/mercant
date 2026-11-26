import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, EmptyState, ErrorState, ProgressBar } from '../components';
import { claimAchievement, getAchievementsWithProgress, type AchievementWithProgress } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { IconCheck, IconTrophy } from '../lib/icons';

const CATEGORY_LABEL: Record<string, string> = {
  trading: 'Торговля',
  collections: 'Коллекции',
  business: 'Предприятия',
  quests: 'Задания',
};

export default function Achievements() {
  const [achievements, setAchievements] = createSignal<AchievementWithProgress[] | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const { user } = useUserStore();
  const wallet = useWallet();

  const load = () => {
    setError(null);
    setAchievements(null);
    getAchievementsWithProgress(user().id)
      .then(setAchievements)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const claim = async (a: AchievementWithProgress) => {
    if (busy()) return;
    setBusy(true);
    try {
      const r = await claimAchievement(a.id, user().id);
      toast(`Достижение «${a.title}»: +${fmt(r.cr)} CR · ${fmt(r.xp)} XP`, 'ok');
      wallet.refresh();
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось получить награду', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={achievements()} fallback={<div style={{ display: 'grid', gap: '10px' }}>{Array.from({ length: 4 }, () => <div class="sk" style={{ height: '120px', 'border-radius': '16px' }} />)}</div>}>
          <Show
            when={achievements()!.length > 0}
            fallback={<EmptyState icon={<IconTrophy size={26} />} title="Достижений нет" note="Торгуйте, собирайте коллекции и стройте предприятия — прогресс появится здесь." />}
          >
            <div style={{ display: 'grid', gap: '10px' }}>
              <For each={achievements()!}>
                {(a) => {
                  const step = () => {
                    const s = (a.tier_requirements as { step?: number })?.step;
                    return Number.isFinite(s) && s! > 0 ? s! : 1;
                  };
                  const ready = () => a.current_tier > 0 && !a.claimed_at;
                  const pct = () => Math.min(100, Math.round((a.progress / (step() * Math.max(1, a.max_tier))) * 100));
                  return (
                    <div class="card card-tight">
                      <div class="flex between g8 mb8">
                        <div class="flex g10" style={{ 'min-width': 0 }}>
                          <span class="ico" style={ready() ? { color: 'var(--gold)' } : undefined}>
                            <IconTrophy size={18} />
                          </span>
                          <div style={{ 'min-width': 0 }}>
                            <div class="ellip" style={{ 'font-weight': 700, 'font-size': '14px' }}>{a.title}</div>
                            <div class="small dim">{CATEGORY_LABEL[a.category] ?? a.category}</div>
                          </div>
                        </div>
                        <span class="chip-tag" style={{ '--rc': ready() ? 'var(--gold)' : 'var(--tx-3)' }}>
                          {a.current_tier} / {a.max_tier}
                        </span>
                      </div>
                      <div class="small dim mb8" style={{ 'line-height': 1.4 }}>{a.description}</div>
                      <ProgressBar value={pct()} variant={ready() ? 'gold' : 'plain'} />
                      <div class="flex between mt8">
                        <span class="small dim">
                          Награда: {fmt(a.reward_cr)} CR · {fmt(a.reward_xp)} XP
                        </span>
                        <Show
                          when={a.claimed_at}
                          fallback={
                            <Show when={ready()} fallback={<span class="chip-tag" style={{ '--rc': 'var(--tx-3)' }}>в процессе</span>}>
                              <Button variant="primary" size="sm" claim disabled={busy()} onClick={() => claim(a)}>
                                Забрать
                              </Button>
                            </Show>
                          }
                        >
                          <span class="chip-tag" style={{ '--rc': 'var(--green)' }}>
                            <IconCheck size={11} /> получено
                          </span>
                        </Show>
                      </div>
                    </div>
                  );
                }}
              </For>
            </div>
            <div class="small dim center mt12">
              Прогресс считается из твоих действий: покупки, продажи, обмены, предприятия и коллекции.
            </div>
          </Show>
        </Show>
      </Show>
    </div>
  );
}
