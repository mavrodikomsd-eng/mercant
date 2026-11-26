import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, ErrorState, Section, Sheet } from '../components';
import { createClan, donateClan, getClans, joinClan, leaveClan, upgradeClan, type ClansOverview } from '../lib/api';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { IconCrown, IconUsers } from '../lib/icons';

export default function Clans() {
  const [data, setData] = createSignal<ClansOverview | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [createOpen, setCreateOpen] = createSignal(false);
  const [name, setName] = createSignal('');
  const [tag, setTag] = createSignal('');
  const [desc, setDesc] = createSignal('');
  const [donateAmt, setDonateAmt] = createSignal('500');
  const wallet = useWallet();

  const load = () => {
    setError(null);
    getClans()
      .then(setData)
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить кланы'));
  };

  onMount(load);

  const submitCreate = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      const r = await createClan(name().trim(), tag().trim(), desc().trim());
      if (typeof r.balance_after === 'number') wallet.set(r.balance_after);
      setCreateOpen(false);
      setName('');
      setTag('');
      setDesc('');
      toast('Клан создан!', 'ok');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось создать клан', 'err');
    }
    setBusy(false);
  };

  const join = async (id: string) => {
    if (busy()) return;
    setBusy(true);
    try {
      await joinClan(id);
      toast('Ты вступил в клан!', 'ok');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось вступить', 'err');
    }
    setBusy(false);
  };

  const leave = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await leaveClan();
      toast('Ты покинул клан');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка при выходе', 'err');
    }
    setBusy(false);
  };

  const donate = async () => {
    const amt = parseInt(donateAmt(), 10);
    if (!Number.isFinite(amt) || amt < 100) return toast('Минимум 100 CR', 'err');
    setBusy(true);
    try {
      const r = await donateClan(amt);
      if (typeof r.balance_after === 'number') wallet.set(r.balance_after);
      toast(`Внесено ${fmt(amt)} CR в казну клана`, 'ok');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось внести CR', 'err');
    }
    setBusy(false);
  };

  const upgrade = async () => {
    setBusy(true);
    try {
      const r = await upgradeClan();
      toast(`Клан улучшен до ${r.level} ур.!`, 'ok');
      load();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось улучшить клан', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={data()} fallback={<div class="sk" style={{ height: '240px', 'border-radius': '16px' }} />}>
          {(d) => (
            <>
              <Show
                when={d().my_clan}
                fallback={
                  <Card hero class="mb12 flex between g10">
                    <div>
                      <div style={{ 'font-weight': 700, 'font-size': '14.5px' }}>Ты не в клане</div>
                      <div class="small dim">Вступи в синдикат из списка ниже или создай свой за {fmt(d().create_cost_cr)} CR.</div>
                    </div>
                    <Button variant="primary" size="sm" onClick={() => setCreateOpen(true)}>
                      Создать
                    </Button>
                  </Card>
                }
              >
                {(c) => (
                  <Card hero class="mb12">
                    <div class="flex between g8 mb8">
                      <div>
                        <div style={{ 'font-weight': 800, 'font-size': '16px' }}>
                          [{c().tag}] {c().name}
                        </div>
                        <div class="small dim">
                          Уровень {c().level} · участников {c().members.length} / {c().member_limit}
                        </div>
                      </div>
                      <span class="num small" style={{ color: 'var(--gold)', 'font-weight': 700 }}>
                        Казна: {fmt(c().bank_cr)} CR
                      </span>
                    </div>
                    <Show when={c().description}>
                      <div class="small muted mb10">{c().description}</div>
                    </Show>
                    <div class="flex g8 mb10">
                      <input
                        class="input grow"
                        inputmode="numeric"
                        value={donateAmt()}
                        onInput={(e) => setDonateAmt(e.currentTarget.value)}
                        placeholder="Сумма в казну"
                      />
                      <Button variant="primary" size="sm" disabled={busy()} onClick={donate}>
                        Внести CR
                      </Button>
                    </div>
                    <div class="flex g8 mb12">
                      <Show when={c().my_role === 'leader' || c().my_role === 'officer'}>
                        <Button
                          variant="soft"
                          size="sm"
                          class="grow"
                          disabled={busy() || c().level >= 10 || c().bank_cr < c().upgrade_cost_cr}
                          onClick={upgrade}
                        >
                          {c().level >= 10 ? 'Макс. уровень' : `Улучшить (${fmt(c().upgrade_cost_cr)} CR)`}
                        </Button>
                      </Show>
                      <Button variant="soft" size="sm" disabled={busy()} onClick={leave}>
                        Выйти
                      </Button>
                    </div>
                    <div class="small dim mb6">Участники</div>
                    <For each={c().members}>
                      {(m) => (
                        <div class="row">
                          <span class="grow ellip" style={{ 'font-weight': 650, 'font-size': '13px' }}>
                            {m.username ? `@${m.username}` : 'Игрок'}
                            <Show when={m.role === 'leader'}>
                              <span class="ico" style={{ color: 'var(--gold)', 'margin-left': '4px', display: 'inline-grid', 'vertical-align': 'middle' }}>
                                <IconCrown size={12} />
                              </span>
                            </Show>
                          </span>
                          <span class="num small dim">{fmt(m.contributed_cr)} CR</span>
                        </div>
                      )}
                    </For>
                  </Card>
                )}
              </Show>

              <Section title="Рейтинг кланов">
                <Show
                  when={d().leaderboard.length > 0}
                  fallback={<EmptyState icon={<IconUsers size={24} />} title="Кланов пока нет" note="Создай первый синдикат в игре!" />}
                >
                  <div style={{ display: 'grid', gap: '8px' }}>
                    <For each={d().leaderboard}>
                      {(cl) => (
                        <Card tight class="flex between g10">
                          <div style={{ 'min-width': 0 }}>
                            <div class="ellip" style={{ 'font-weight': 700, 'font-size': '13.5px' }}>
                              [{cl.tag}] {cl.name}
                            </div>
                            <div class="small dim">
                              Ур. {cl.level} · {cl.members_count}/{cl.member_limit} чел. · Казна {fmt(cl.bank_cr)} CR
                            </div>
                          </div>
                          <Show when={!d().my_clan && cl.members_count < cl.member_limit}>
                            <Button variant="soft" size="sm" disabled={busy()} onClick={() => join(cl.id)}>
                              Вступить
                            </Button>
                          </Show>
                        </Card>
                      )}
                    </For>
                  </div>
                </Show>
              </Section>
            </>
          )}
        </Show>
      </Show>

      <Sheet open={createOpen()} title="Создать клан" onClose={() => setCreateOpen(false)}>
        <label class="label">Название (3–32 символа)</label>
        <input class="input mb10" placeholder="Например: Бункер-42" value={name()} onInput={(e) => setName(e.currentTarget.value)} />
        <label class="label">Тег (2–6 символов)</label>
        <input class="input mb10" placeholder="BNKR" value={tag()} onInput={(e) => setTag(e.currentTarget.value.toUpperCase())} />
        <label class="label">Описание</label>
        <input class="input mb12" placeholder="Цель и девиз синдиката" value={desc()} onInput={(e) => setDesc(e.currentTarget.value)} />
        <Button variant="primary" block disabled={busy()} onClick={submitCreate}>
          {busy() ? 'Создаём…' : `Создать за ${fmt(data()?.create_cost_cr ?? 3000)} CR`}
        </Button>
      </Sheet>
    </div>
  );
}
