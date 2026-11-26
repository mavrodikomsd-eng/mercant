import { createSignal, For, onCleanup, onMount, Show } from 'solid-js';
import { Button, Card } from '../components';
import { casinoCrashCashout, casinoCrashStart, casinoCrashStatus, casinoOpenCase, casinoWheelSpin } from '../lib/api';
import { useUserStore } from '../stores/user';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { IconCoins, IconInfo, IconSparkle } from '../lib/icons';

export default function Casino() {
  const [tab, setTab] = createSignal<'crash' | 'case' | 'wheel'>('crash');
  return (
    <div class="page">
      <div class="seg mb12">
        <button classList={{ on: tab() === 'crash' }} onClick={() => setTab('crash')}>
          Краш
        </button>
        <button classList={{ on: tab() === 'case' }} onClick={() => setTab('case')}>
          Кейс
        </button>
        <button classList={{ on: tab() === 'wheel' }} onClick={() => setTab('wheel')}>
          Колесо
        </button>
      </div>

      <Show when={tab() === 'crash'} fallback={<Show when={tab() === 'case'} fallback={<WheelGame />}><CaseGame /></Show>}>
        <CrashGame />
      </Show>

      <Card class="card-tight flex g10 mt12">
        <span class="ico"><IconInfo size={17} /></span>
        <div class="small dim" style={{ 'line-height': 1.45 }}>
          Все игры ведутся только на игровую валюту CR и не связаны с реальными деньгами. Исход каждого раунда решает сервер.
        </div>
      </Card>
    </div>
  );
}

/* ================= КРАШ ================= */

const GROWTH_RATE = 0.12; // множитель = e^(0.12·t): ×2 за ~5.8 с

function CrashGame() {
  const [bet, setBet] = createSignal('500');
  const [phase, setPhase] = createSignal<'idle' | 'flying' | 'crashed' | 'cashed'>('idle');
  const [mult, setMult] = createSignal(1);
  const [history, setHistory] = createSignal<number[]>([]);
  const [busy, setBusy] = createSignal(false);
  const [resultText, setResultText] = createSignal('');

  const wallet = useWallet();
  const { user } = useUserStore();
  let roundId = '';
  let raf = 0;
  let pollTimer: ReturnType<typeof setInterval> | undefined;
  let t0 = 0;

  const betValue = () => parseInt(bet(), 10) || 0;

  const stopLoop = () => {
    cancelAnimationFrame(raf);
    if (pollTimer) {
      clearInterval(pollTimer);
      pollTimer = undefined;
    }
  };

  const finishCrashed = (at: number) => {
    stopLoop();
    setMult(at);
    setPhase('crashed');
    setHistory((h) => [at, ...h].slice(0, 10));
  };

  const tick = (now: number) => {
    if (phase() !== 'flying') return;
    const t = (now - t0) / 1000;
    setMult(Math.exp(GROWTH_RATE * t));
    raf = requestAnimationFrame(tick);
  };

  const start = async () => {
    if (busy()) return;
    const b = betValue();
    if (b <= 0) return toast('Введите ставку', 'err');
    setBusy(true);
    try {
      const r = await casinoCrashStart(user().id, b);
      roundId = r.round_id;
      wallet.set(r.balance_after);
      setMult(1);
      setResultText('');
      setPhase('flying');
      t0 = performance.now();
      raf = requestAnimationFrame(tick);
      let inFlight = false;
      pollTimer = setInterval(async () => {
        if (inFlight || phase() !== 'flying' || !roundId) return;
        inFlight = true;
        try {
          const st = await casinoCrashStatus(roundId);
          if (phase() === 'flying') {
            if (st.crashed) {
              finishCrashed(st.crash_at ?? st.multiplier);
              wallet.set(st.balance_after);
            } else {
              // Не даём локальному счётчику обогнать серверный статус сильно вперёд
              setMult((cur) => Math.max(cur, st.multiplier));
            }
          }
        } catch {
          // Игнорируем разовые сетевые ошибки опроса
        } finally {
          inFlight = false;
        }
      }, 150);
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Раунд не начался', 'err');
    }
    setBusy(false);
  };

  const cashout = async () => {
    if (phase() !== 'flying') return;
    const m = mult();
    setBusy(true);
    try {
      const r = await casinoCrashCashout(user().id, roundId, m);
      stopLoop();
      if (r.won) {
        const finalM = r.multiplier ?? m;
        setMult(finalM);
        setPhase('cashed');
        setResultText(`Забрал ×${finalM.toFixed(2)} · +${fmt(r.payout)} CR`);
        if (r.crash_at) setHistory((h) => [r.crash_at!, ...h].slice(0, 10));
        toast(`Выигрыш: +${fmt(r.payout)} CR`);
      } else {
        finishCrashed(r.crash_at ?? r.multiplier ?? m);
        setResultText('');
      }
      wallet.set(r.balance_after);
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось забрать', 'err');
    }
    setBusy(false);
  };

  onCleanup(stopLoop);

  const multClass = () =>
    phase() === 'crashed' ? 'crash-mult crashed' : phase() === 'cashed' ? 'crash-mult cashed' : 'crash-mult';

  const betChips = [100, 500, 1000];

  return (
    <>
      {/* История раундов */}
      <div class="flex g6 mb8 no-sb" style={{ 'overflow-x': 'auto' }}>
        <For each={history()}>
          {(h) => (
            <span class="hist-chip" classList={{ low: h < 2, high: h >= 5 }}>
              ×{h.toFixed(2)}
            </span>
          )}
        </For>
        <Show when={history().length === 0}>
          <span class="small dim">Первый раунд — история появится здесь</span>
        </Show>
      </div>

      {/* Сцена */}
      <Card hero class="crash-stage">
        <div class="crash-mult-wrap">
          <div class={multClass()}>{mult().toFixed(2)}×</div>
          <div class="crash-note">
            <Show when={phase() === 'idle'}>Сделай ставку и запусти раунд</Show>
            <Show when={phase() === 'flying'}>Забери, пока не улетел</Show>
            <Show when={phase() === 'crashed'}>
              <span style={{ color: 'var(--red)' }}>Улетел на ×{mult().toFixed(2)} — ставка сгорела</span>
            </Show>
            <Show when={phase() === 'cashed'}>
              <span style={{ color: 'var(--green)' }}>{resultText()}</span>
            </Show>
          </div>
        </div>
        <div class={`crash-rocket ${phase() === 'flying' ? 'go' : ''}`}>
          <IconSparkle size={20} />
        </div>
      </Card>

      {/* Ставка */}
      <div class="chips no-sb mt12">
        <For each={betChips}>
          {(c) => (
            <button class="chip" classList={{ on: betValue() === c }} disabled={phase() === 'flying'} onClick={() => setBet(String(c))}>
              {fmt(c)} CR
            </button>
          )}
        </For>
      </div>
      <div class="mt10">
        <input
          class="input"
          inputmode="numeric"
          value={bet()}
          disabled={phase() === 'flying'}
          onInput={(e) => setBet(e.currentTarget.value)}
        />
      </div>

      {/* Действие */}
      <Show
        when={phase() !== 'flying'}
        fallback={
          <Button variant="success" size="lg" block class="mt12 claim" disabled={busy()} onClick={cashout}>
            Забрать ×{mult().toFixed(2)} · {fmt(Math.floor(betValue() * mult()))} CR
          </Button>
        }
      >
        <Button
          variant="primary"
          size="lg"
          block
          class="mt12"
          disabled={busy() || betValue() <= 0}
          onClick={start}
        >
          {busy() ? 'Запускаем…' : `Поставить ${fmt(betValue())} CR`}
        </Button>
      </Show>

      <div class="small dim center mt8">
        Преимущество заведения 10% · точка краша скрыта на сервере до завершения раунда
      </div>
    </>
  );
}

/* ================= КЕЙС ================= */

interface CaseCell {
  label: string;
  tier: 0 | 1 | 2 | 3 | 4;
}

const CASE_COST = 300;
const CELL_W = 92;
const CELL_GAP = 8;
const WINNER_INDEX = 42;
const STRIP_LEN = 48;

function CaseGame() {
  const [phase, setPhase] = createSignal<'idle' | 'spinning' | 'done'>('idle');
  const [strip, setStrip] = createSignal<CaseCell[]>([]);
  const [offset, setOffset] = createSignal(0);
  const [result, setResult] = createSignal<{ label: string; tier: number } | null>(null);
  const [busy, setBusy] = createSignal(false);

  const wallet = useWallet();
  const { user } = useUserStore();
  let stripRef: HTMLDivElement | undefined;
  let fallbackTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(fallbackTimer));

  const randomCell = (): CaseCell => {
    const r = Math.random();
    if (r < 0.58) return { label: `${fmt(50)}`, tier: 0 };
    if (r < 0.84) return { label: `${fmt(120)}`, tier: 0 };
    if (r < 0.94) return { label: `${fmt(250)}`, tier: 1 };
    if (r < 0.98) return { label: `${fmt(500)}`, tier: 1 };
    if (r < 0.996) return { label: `${fmt(900)}`, tier: 2 };
    return { label: `${fmt(2000)}`, tier: 3 };
  };

  const cellOf = (reward: { kind: string; cr?: number; item_name?: string }): CaseCell => {
    if (reward.kind === 'item') return { label: 'Хронограф', tier: 4 };
    const cr = reward.cr ?? 0;
    if (cr <= 100) return { label: `${fmt(cr)}`, tier: 0 };
    if (cr <= 400) return { label: `${fmt(cr)}`, tier: 1 };
    if (cr <= 900) return { label: `${fmt(cr)}`, tier: 2 };
    return { label: `${fmt(cr)}`, tier: 3 };
  };

  const open = async () => {
    if (busy() || phase() === 'spinning') return;
    setBusy(true);
    try {
      const reward = await casinoOpenCase(user().id, 'standard');
      wallet.set(reward.balance_after);

      const cells: CaseCell[] = Array.from({ length: STRIP_LEN }, randomCell);
      const win = cellOf(reward);
      cells[WINNER_INDEX] = win;
      setStrip(cells);
      setResult(null);
      // Мгновенный сброс ленты в начало — класс .spinning (transition) ещё не надет,
      // поэтому прыжок в 0 не анимируется. Без этого повторное открытие
      // перелетало бы в ту же точку без движения.
      setOffset(0);

      // Кадром позже: надеваем transition и едем к победителю от нуля
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          setPhase('spinning');
          const wrapW = stripRef?.parentElement?.clientWidth ?? 320;
          const target = WINNER_INDEX * (CELL_W + CELL_GAP) - wrapW / 2 + CELL_W / 2;
          setOffset(target);
          clearTimeout(fallbackTimer);
          fallbackTimer = setTimeout(finish, 4600);
        });
      });
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Кейс не открылся', 'err');
    }
    setBusy(false);
  };

  const finish = () => {
    if (phase() !== 'spinning') return;
    setPhase('done');
    const win = strip()[WINNER_INDEX];
    setResult(win);
    wallet.refresh();
    if (win.tier === 4) toast(`Легендарный предмет: ${win.label}`, 'ok');
    else toast(`Кейс: +${win.label} CR`);
  };

  return (
    <>
      <Card hero class="pop">
        <div class="flex between g8">
          <div class="flex g10">
            <span class="ico" style={{ color: 'var(--gold)' }}><IconCoins size={19} /></span>
            <div>
              <div style={{ 'font-weight': 700, 'font-size': '14px' }}>Стандартный кейс</div>
              <div class="small dim">7 видов награды · до легендарного предмета</div>
            </div>
          </div>
          <div class="end">
            <div class="num" style={{ 'font-size': '15px', color: 'var(--gold-2)', 'font-weight': 600 }}>{fmt(CASE_COST)} CR</div>
            <div class="stat-l">цена открытия</div>
          </div>
        </div>
      </Card>

      <div class="case-window mt12">
        <div class="case-marker" />
        <div
          class="case-strip"
          classList={{ spinning: phase() === 'spinning' }}
          ref={stripRef}
          style={{ transform: `translateX(${-offset()}px)` }}
          onTransitionEnd={finish}
        >
          <Show when={strip().length > 0} fallback={<div class="case-empty small dim">Нажми «Открыть кейс»</div>}>
            <For each={strip()}>
              {(c) => (
                <div class={`case-cell t${c.tier}`}>
                  {c.tier === 4 ? <IconSparkle size={16} /> : null}
                  <span class="num">{c.label}</span>
                  <span class="case-cell-sub">{c.tier === 4 ? 'предмет' : 'CR'}</span>
                </div>
              )}
            </For>
          </Show>
        </div>
      </div>

      <Show when={result()}>
        <Card tight class="mt12">
          <div class="flex g10">
            <span class="ico" style={{ color: result()!.tier >= 3 ? 'var(--purple)' : result()!.tier === 2 ? 'var(--blue)' : 'var(--green)' }}>
              <IconCoins size={17} />
            </span>
            <div class="grow">
              <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>
                {result()!.tier === 4 ? `Выпал предмет: ${result()!.label}` : `Выпало: ${result()!.label} CR`}
              </div>
              <div class="small dim">
                {result()!.tier === 4 ? 'Забери его в инвентаре' : 'Начислено на баланс'}
              </div>
            </div>
          </div>
        </Card>
      </Show>

      <Button
        variant="primary"
        size="lg"
        block
        class="mt12"
        disabled={busy() || phase() === 'spinning'}
        onClick={open}
      >
        {phase() === 'spinning' ? 'Кейс открывается…' : `Открыть за ${fmt(CASE_COST)} CR`}
      </Button>
      <div class="small dim center mt8">
        Предмет из кейса попадает прямо в инвентарь и остаётся навсегда
      </div>
    </>
  );
}

/* ================= КОЛЕСО ФОРТУНЫ ================= */

// 12 визуальных секторов (каждый множитель выпадает дважды) — веса на сервере
const WHEEL_SECTORS = [0, 2, 0.5, 5, 1, 10, 0, 5, 0.5, 2, 1, 10];

const SECTOR_COLORS: Record<string, string> = {
  '0': '#232B3A',
  '0.5': 'var(--blue)',
  '1': 'var(--green)',
  '2': 'var(--gold)',
  '5': 'var(--purple)',
  '10': 'var(--red)',
};

function WheelGame() {
  const [bet, setBet] = createSignal('500');
  const [phase, setPhase] = createSignal<'idle' | 'spinning' | 'done'>('idle');
  const [rotation, setRotation] = createSignal(0);
  const [result, setResult] = createSignal<{ multiplier: number; payout: number } | null>(null);
  const [busy, setBusy] = createSignal(false);

  const wallet = useWallet();
  const { user } = useUserStore();
  let wheelTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(wheelTimer));

  const betValue = () => parseInt(bet(), 10) || 0;

  const wheelGradient = () =>
    `conic-gradient(${WHEEL_SECTORS.map((m, i) => {
      const a = i * 30;
      const b = (i + 1) * 30;
      return `${SECTOR_COLORS[String(m)]} ${a}deg ${b}deg`;
    }).join(', ')})`;

  const spin = async () => {
    if (busy() || phase() === 'spinning') return;
    const b = betValue();
    if (b <= 0) return toast('Введите ставку', 'err');
    setBusy(true);
    try {
      const r = await casinoWheelSpin(user().id, b);
      wallet.set(r.balance_after);
      setResult(null);
      setPhase('spinning');

      // Сектор с выпавшим множителем (каждый на колесе дважды — берём любой)
      const idx = WHEEL_SECTORS.findIndex((m) => Math.abs(m - r.multiplier) < 1e-6);
      const jitter = Math.random() * 16 - 8; // лёгкий разброс внутри сектора
      const landMod = (((360 - (idx * 30 + 15) + jitter) % 360) + 360) % 360;
      const current = rotation();
      const currentMod = ((current % 360) + 360) % 360;
      const delta = (((landMod - currentMod) % 360) + 360) % 360;
      setRotation(current + 360 * 5 + delta);
      setResult({ multiplier: r.multiplier, payout: r.payout });
      clearTimeout(wheelTimer);
      wheelTimer = setTimeout(finish, 4600);
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Колесо не закрутилось', 'err');
    }
    setBusy(false);
  };

  const finish = () => {
    if (phase() !== 'spinning') return;
    setPhase('done');
    const r = result();
    if (!r) return;
    if (r.payout > 0) toast(`Колесо: ×${r.multiplier} · +${fmt(r.payout)} CR`, 'ok');
    else toast('Колесо: мимо — ставка сгорела');
  };

  const betChips = [100, 500, 1000];

  return (
    <>
      {/* Сцена */}
      <Card hero class="wheel-stage">
        <div class="wheel-pointer" />
        <div
          class="wheel"
          style={{
            background: wheelGradient(),
            transform: `rotate(${rotation()}deg)`,
          }}
          onTransitionEnd={finish}
        >
          <For each={WHEEL_SECTORS}>
            {(m, i) => (
              <span class="wheel-label" style={{ transform: `rotate(${i() * 30 + 15}deg)` }}>
                <span class="wheel-label-in" style={{ color: m === 0 ? 'var(--tx-2)' : '#0E1420' }}>
                  {m === 0 ? '—' : `×${m}`}
                </span>
              </span>
            )}
          </For>
        </div>
        <div class="wheel-hub num">
          <Show when={result() && phase() === 'done'} fallback="CR">
            ×{result()!.multiplier}
          </Show>
        </div>
      </Card>

      <Show when={result() && phase() === 'done'}>
        <Card tight class="mt12">
          <div class="flex g10">
            <span class="ico" style={{ color: result()!.payout > 0 ? 'var(--green)' : 'var(--tx-3)' }}>
              <IconCoins size={17} />
            </span>
            <div class="grow">
              <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>
                {result()!.payout > 0 ? `Выпало ×${result()!.multiplier} — +${fmt(result()!.payout)} CR` : 'Мимо — ставка сгорела'}
              </div>
              <div class="small dim">{result()!.payout > 0 ? 'Начислено на баланс' : 'Попробуй ещё раз'}</div>
            </div>
          </div>
        </Card>
      </Show>

      {/* Ставка */}
      <div class="chips no-sb mt12">
        <For each={betChips}>
          {(c) => (
            <button class="chip" classList={{ on: betValue() === c }} disabled={phase() === 'spinning'} onClick={() => setBet(String(c))}>
              {fmt(c)} CR
            </button>
          )}
        </For>
      </div>
      <div class="mt10">
        <input
          class="input"
          inputmode="numeric"
          value={bet()}
          disabled={phase() === 'spinning'}
          onInput={(e) => setBet(e.currentTarget.value)}
        />
      </div>

      <Button
        variant="primary"
        size="lg"
        block
        class="mt12"
        disabled={busy() || phase() === 'spinning' || betValue() <= 0}
        onClick={spin}
      >
        {phase() === 'spinning' ? 'Колесо крутится…' : `Крутить за ${fmt(betValue())} CR`}
      </Button>
      <div class="small dim center mt8">
        Преимущество заведения ~4% · сектор выбирается сервером до вращения
      </div>
    </>
  );
}
