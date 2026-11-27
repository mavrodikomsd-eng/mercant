import { createSignal, For, onCleanup, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, ErrorState, ItemGlyph, Section, Sheet } from '../components';
import { buyCaseKey, getCases, getItems, openCase, type CasesOverview, type Item, type OpenCaseResult } from '../lib/api';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt, timeAgo } from '../lib/format';
import { rarityClass, rarityLabel } from '../lib/rarity';
import { IconBox, IconSparkle } from '../lib/icons';

interface ReelSlot {
  name: string;
  rarity: string;
  isWin?: boolean;
}

const CASE_STYLE: Record<string, { grad: string; accent: string; odds: string }> = {
  go_parcel: {
    grad: 'linear-gradient(135deg, rgba(67,217,155,0.28), rgba(24,36,59,0.9))',
    accent: 'var(--green)',
    odds: 'Common – Rare · 1% Legendary',
  },
  bunker_safe: {
    grad: 'linear-gradient(135deg, rgba(98,168,255,0.32), rgba(180,140,255,0.26))',
    accent: 'var(--blue)',
    odds: 'Uncommon+ · 15% Epic · 3% Legendary',
  },
  imperial: {
    grad: 'linear-gradient(135deg, rgba(255,181,69,0.38), rgba(185,143,79,0.25))',
    accent: 'var(--amber)',
    odds: 'Rare+ · 30% Epic · 8% Legendary',
  },
};

const CONFETTI_COLORS = ['#FFB545', '#43D99B', '#62A8FF', '#B48CFF', '#FF6C81', '#F0D9A8'];
const RARITY_ORDER: Record<string, number> = { common: 0, uncommon: 1, rare: 2, epic: 3, legendary: 4 };
const SLOT_STEP = 112; // 104px + 8px gap
const WIN_INDEX = 27;
const TOTAL_SLOTS = 34;

function haptic(type: 'light' | 'medium' | 'heavy' | 'success') {
  const hf = (window as unknown as {
    Telegram?: { WebApp?: { HapticFeedback?: { impactOccurred?: (s: string) => void; notificationOccurred?: (t: string) => void } } };
  }).Telegram?.WebApp?.HapticFeedback;
  if (!hf) return;
  if (type === 'success') hf.notificationOccurred?.('success');
  else hf.impactOccurred?.(type);
}

export default function Cases() {
  const [data, setData] = createSignal<CasesOverview | null>(null);
  const [catalog, setCatalog] = createSignal<Item[]>([]);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);

  const [spinOpen, setSpinOpen] = createSignal(false);
  const [spinCase, setSpinCase] = createSignal<{ code: string; name: string; useKey: boolean } | null>(null);
  const [reel, setReel] = createSignal<ReelSlot[]>([]);
  const [reelOffset, setReelOffset] = createSignal(0);
  const [reelAnim, setReelAnim] = createSignal(false);
  const [landed, setLanded] = createSignal(false);
  const [won, setWon] = createSignal<OpenCaseResult | null>(null);

  let wrapEl: HTMLDivElement | undefined;
  let spinTimer: number | undefined;
  let tickTimer: number | undefined;
  const wallet = useWallet();

  const load = () => {
    setError(null);
    getCases()
      .then(setData)
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить кейсы'));
  };

  onMount(() => {
    load();
    getItems()
      .then((list) => setCatalog(list.filter((x) => x.is_active)))
      .catch(() => {});
  });

  onCleanup(() => {
    if (spinTimer) clearTimeout(spinTimer);
    if (tickTimer) clearInterval(tickTimer);
  });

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

  const buildReel = (minRarity: string, winner: OpenCaseResult): ReelSlot[] => {
    const minRank = RARITY_ORDER[minRarity] ?? 0;
    const pool = catalog().filter((it) => (RARITY_ORDER[it.rarity] ?? 0) >= minRank);
    const fallback: ReelSlot[] = [
      { name: 'Противогаз ГП-5', rarity: 'common' },
      { name: 'Дозиметр ДП-5В', rarity: 'uncommon' },
      { name: 'Противогаз ПМК-2', rarity: 'rare' },
      { name: 'Телефон ТА-57', rarity: 'epic' },
      { name: 'Пульт «Бункер-42»', rarity: 'legendary' },
    ];
    const slots: ReelSlot[] = [];
    for (let i = 0; i < TOTAL_SLOTS; i++) {
      if (i === WIN_INDEX) {
        slots.push({ name: winner.item_name, rarity: winner.rarity, isWin: true });
      } else if (pool.length > 0) {
        const pick = pool[Math.floor(Math.random() * pool.length)];
        slots.push({ name: pick.name, rarity: pick.rarity });
      } else {
        slots.push(fallback[i % fallback.length]);
      }
    }
    return slots;
  };

  const open = async (code: string, name: string, minRarity: string, useKey: boolean) => {
    if (busy()) return;
    setBusy(true);
    if (spinTimer) clearTimeout(spinTimer);
    if (tickTimer) clearInterval(tickTimer);

    try {
      const r = await openCase(code, useKey);
      wallet.set(r.balance_after);
      load();

      setWon(r);
      setSpinCase({ code, name, useKey });
      setLanded(false);
      setReelAnim(false);
      setReelOffset(0);
      setReel(buildReel(minRarity, r));
      setSpinOpen(true);

      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          const viewW = wrapEl?.clientWidth ?? 340;
          const jitter = Math.round((Math.random() - 0.5) * 44);
          const target = WIN_INDEX * SLOT_STEP + 52 - viewW / 2 + jitter;
          setReelAnim(true);
          setReelOffset(target);
        });
      });

      let ticks = 0;
      tickTimer = window.setInterval(() => {
        ticks += 1;
        haptic('light');
        if (ticks >= 14 && tickTimer) clearInterval(tickTimer);
      }, 210);

      spinTimer = window.setTimeout(() => {
        if (tickTimer) clearInterval(tickTimer);
        setLanded(true);
        haptic('success');
      }, 3900);
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось открыть кейс', 'err');
    }
    setBusy(false);
  };

  const closeSpin = () => {
    if (spinTimer) clearTimeout(spinTimer);
    if (tickTimer) clearInterval(tickTimer);
    setSpinOpen(false);
    setWon(null);
  };

  const skipSpin = () => {
    if (!landed()) {
      if (spinTimer) clearTimeout(spinTimer);
      if (tickTimer) clearInterval(tickTimer);
      setLanded(true);
      haptic('success');
    }
  };

  return (
    <div class="page">
      <Card hero class="mb12 flex between g10 case-hero case-hero-imperial">
        <div>
          <div style={{ 'font-weight': 700, 'font-size': '15px' }}>🔑 Ключи от кейсов</div>
          <div class="small dim">
            У тебя: <b style={{ color: 'var(--gold-2)' }}>{data()?.keys ?? 0}</b> шт. · падают за контракты NPC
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
                <div style={{ display: 'grid', gap: '12px' }}>
                  <For each={d().cases}>
                    {(c) => {
                      const st = CASE_STYLE[c.code] ?? CASE_STYLE.go_parcel;
                      return (
                        <Card hero class={`case-hero case-hero-${c.code}`}>
                          <div class="flex g12 mb10">
                            <div class="case-badge-icon" style={{ background: st.grad, color: st.accent }}>
                              <IconBox size={24} />
                            </div>
                            <div class="grow" style={{ 'min-width': 0 }}>
                              <div style={{ 'font-weight': 800, 'font-size': '15px' }}>{c.name}</div>
                              <div class="small" style={{ color: st.accent, 'font-weight': 650 }}>{st.odds}</div>
                            </div>
                          </div>
                          <div class="small muted mb12" style={{ 'line-height': 1.45 }}>
                            {c.description}
                          </div>
                          <div class="flex g8">
                            <Button variant="primary" class="grow" disabled={busy()} onClick={() => open(c.code, c.name, c.min_rarity, false)}>
                              Открыть за {fmt(c.price_cr)} CR
                            </Button>
                            <Button
                              variant="soft"
                              class="grow"
                              disabled={busy() || d().keys < c.key_cost}
                              onClick={() => open(c.code, c.name, c.min_rarity, true)}
                            >
                              🔑 За {c.key_cost} кл.
                            </Button>
                          </div>
                        </Card>
                      );
                    }}
                  </For>
                </div>
              </Section>

              <Section title="Последние открытия">
                <Show
                  when={d().recent.length > 0}
                  fallback={<EmptyState icon={<IconSparkle size={22} />} title="Пока не открывал" note="Открой первый кейс выше — барабан закрутится сразу." />}
                >
                  <Card class="card-tight">
                    <For each={d().recent}>
                      {(r) => (
                        <div class={`row ${rarityClass(r.rarity)}`}>
                          <span class="tile-icon" style={{ width: '40px', height: '40px', flex: 'none' }}>
                            <ItemGlyph name={r.item_name} size={24} />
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

      {/* Рулетка открытия кейса */}
      <Sheet open={spinOpen()} title={spinCase()?.name ?? 'Открытие кейса'} onClose={closeSpin}>
        <Show
          when={landed() && won()}
          fallback={
            <div>
              <div class="case-reel-wrap" ref={wrapEl}>
                <div class="case-pointer" />
                <div
                  class="case-reel"
                  style={{
                    transform: `translate3d(-${reelOffset()}px, 0, 0)`,
                    transition: reelAnim() ? 'transform 3.8s cubic-bezier(0.08, 0.85, 0.14, 1)' : 'none',
                  }}
                >
                  <For each={reel()}>
                    {(slot) => (
                      <div class={`case-slot ${rarityClass(slot.rarity)}`}>
                        <ItemGlyph name={slot.name} size={42} />
                        <div class="case-slot-name">{slot.name}</div>
                      </div>
                    )}
                  </For>
                </div>
              </div>
              <div class="small dim center mb12">Барабан останавливается…</div>
              <Button variant="soft" block onClick={skipSpin}>
                Пропустить анимацию
              </Button>
            </div>
          }
        >
          <Show when={won()} keyed>
            {(r) => (
              <div class={`center case-win-stage ${rarityClass(r.rarity)}`}>
                <div class="confetti-box">
                  <For each={Array.from({ length: 18 }, (_, i) => i)}>
                    {(i) => (
                      <span
                        class="confetti-p"
                        style={{
                          left: `${5 + ((i * 19) % 90)}%`,
                          background: CONFETTI_COLORS[i % CONFETTI_COLORS.length],
                          'animation-delay': `${(i % 6) * 0.08}s`,
                        }}
                      />
                    )}
                  </For>
                </div>
                <div class="case-win-icon">
                  <ItemGlyph name={r.item_name} size={52} />
                </div>
                <div style={{ 'font-weight': 800, 'font-size': '18px' }}>{r.item_name}</div>
                <div class="flex g8 mt8" style={{ 'justify-content': 'center' }}>
                  <span class="chip-tag">{rarityLabel(r.rarity)}</span>
                  <Show when={r.is_limited}>
                    <span class="chip-tag" style={{ '--rc': 'var(--gold)' }}>Лимит</span>
                  </Show>
                </div>
                <div class="small dim mt10">Предмет уже добавлен в твой инвентарь!</div>
                <Button variant="primary" block class="mt16" onClick={closeSpin}>
                  Забрать
                </Button>
              </div>
            )}
          </Show>
        </Show>
      </Sheet>
    </div>
  );
}
