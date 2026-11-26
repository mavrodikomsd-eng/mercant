import { createMemo, createSignal, For, onCleanup, onMount, Show } from 'solid-js';
import { Button, Card, ProgressBar } from '../components';
import {
  finishMinigame,
  getGamesSummary,
  startMinigame,
  type GamesSummary,
  type MinigameId,
} from '../lib/api';
import { useWallet } from '../stores/wallet';
import { toast } from '../stores/toast';
import { fmt } from '../lib/format';
import { IconDice, IconTrophy } from '../lib/icons';

const W = 340;
const H = 410;

const GAME_META: Record<MinigameId, { title: string; subtitle: string; rewardNote: string }> = {
  jump: {
    title: 'Меркант Джамп',
    subtitle: 'Веди пальцем по экрану или жми ◀ ▶. Собирай монеты и прыгай выше!',
    rewardNote: '1 CR за 15 очков (до 240 CR за забег)',
  },
  tower: {
    title: 'Башня Мерканта',
    subtitle: 'Тапай по экрану, чтобы ровно ставить золотые блоки друг на друга.',
    rewardNote: '6 CR за каждый этаж (до 220 CR за забег)',
  },
  catcher: {
    title: 'Ловец артефактов',
    subtitle: 'Двигай сундук пальцем, лови монеты и кристаллы, избегай бомб (30 сек).',
    rewardNote: '1 CR за 3 очка (до 200 CR за забег)',
  },
};

export default function Games() {
  const [game, setGame] = createSignal<MinigameId>('jump');
  const [summary, setSummary] = createSignal<GamesSummary | null>(null);
  const [phase, setPhase] = createSignal<'idle' | 'playing' | 'over'>('idle');
  const [score, setScore] = createSignal(0);
  const [lastReward, setLastReward] = createSignal<number | null>(null);
  const [busy, setBusy] = createSignal(false);
  const wallet = useWallet();

  let canvasRef: HTMLCanvasElement | undefined;
  let rafId = 0;
  let activeRunId = '';
  let leftHeld = false;
  let rightHeld = false;
  let pointerX: number | null = null;
  let tapTrigger = false;

  const stopLoop = () => {
    cancelAnimationFrame(rafId);
    rafId = 0;
  };

  const loadSummary = () => {
    getGamesSummary()
      .then(setSummary)
      .catch(() => {});
  };

  onMount(loadSummary);
  onCleanup(stopLoop);

  const bestForCurrent = createMemo(() => {
    const g = game();
    return summary()?.best_scores.find((x) => x.game === g)?.best_score ?? 0;
  });

  const leadersForCurrent = createMemo(() => {
    const g = game();
    return (summary()?.leaderboard ?? []).filter((x) => x.game === g).slice(0, 5);
  });

  const dailyPct = createMemo(() => {
    const s = summary();
    if (!s) return 0;
    return Math.min(100, (s.daily_earned_cr / Math.max(1, s.daily_cap_cr)) * 100);
  });

  const endGame = async (finalScore: number) => {
    if (phase() !== 'playing') return;
    stopLoop();
    setPhase('over');
    setScore(finalScore);
    const runId = activeRunId;
    activeRunId = '';
    if (!runId) return;
    try {
      const res = await finishMinigame(runId, finalScore);
      setScore(res.score);
      setLastReward(res.reward_cr);
      if (res.reward_cr > 0) {
        wallet.set(res.balance_after);
        toast(`+${fmt(res.reward_cr)} CR за мини-игру!`, 'ok');
      } else if (res.daily_earned_cr >= res.daily_cap_cr) {
        toast('Дневной лимит CR в играх достигнут — счёт в рейтинг засчитан!');
      }
      loadSummary();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось сохранить результат', 'err');
    }
  };

  const runLoop = (mode: MinigameId) => {
    const ctx = canvasRef?.getContext('2d');
    if (!ctx) return;

    if (mode === 'jump') {
      // Doodle Jump состояние
      interface Plat {
        x: number;
        y: number;
        w: number;
        kind: 'norm' | 'move' | 'fragile' | 'spring';
        vx: number;
        broken?: boolean;
      }
      interface Coin {
        x: number;
        y: number;
        taken?: boolean;
      }

      const plats: Plat[] = [];
      const coins: Coin[] = [];
      plats.push({ x: W / 2 - 42, y: H - 38, w: 84, kind: 'norm', vx: 0 });
      let curY = H - 38;
      while (curY > -40) {
        curY -= 46 + Math.random() * 24;
        plats.push({
          x: 16 + Math.random() * (W - 96),
          y: curY,
          w: 66,
          kind: Math.random() < 0.16 ? 'spring' : 'norm',
          vx: 0,
        });
      }

      let px = W / 2;
      let py = H - 62;
      let vx = 0;
      let vy = -8.8;
      let heightScore = 0;
      let bonusScore = 0;
      let lastTs = performance.now();

      const step = (now: number) => {
        if (phase() !== 'playing') return;
        const dt = Math.min(2.2, Math.max(0.4, (now - lastTs) / 16.67));
        lastTs = now;

        // Горизонтальное управление: тач-слежение или кнопки
        if (pointerX !== null) {
          const diff = pointerX - px;
          vx = Math.max(-7.5, Math.min(7.5, diff * 0.22));
        } else if (leftHeld && !rightHeld) {
          vx = -5.4;
        } else if (rightHeld && !leftHeld) {
          vx = 5.4;
        } else {
          vx *= Math.pow(0.84, dt);
        }

        px += vx * dt;
        if (px < -12) px = W + 12;
        if (px > W + 12) px = -12;

        const prevPy = py;
        vy += 0.34 * dt;
        py += vy * dt;

        // Столкновение с платформами при падении вниз
        if (vy > 0) {
          for (const p of plats) {
            if (p.broken) continue;
            if (px + 11 > p.x && px - 11 < p.x + p.w && prevPy + 14 <= p.y + 4 && py + 14 >= p.y) {
              if (p.kind === 'fragile') {
                p.broken = true;
              } else {
                vy = p.kind === 'spring' ? -13.2 : -9.0;
                py = p.y - 14;
              }
              break;
            }
          }
        }

        // Движение платформ и сбор монет
        for (const p of plats) {
          if (p.kind === 'move') {
            p.x += p.vx * dt;
            if (p.x < 8 || p.x + p.w > W - 8) p.vx *= -1;
          }
        }
        for (const c of coins) {
          if (!c.taken && Math.hypot(px - c.x, py - c.y) < 20) {
            c.taken = true;
            bonusScore += 45;
          }
        }

        // Скролл камеры вверх
        if (py < H * 0.42) {
          const dy = H * 0.42 - py;
          py = H * 0.42;
          heightScore += dy;
          for (const p of plats) p.y += dy;
          for (const c of coins) c.y += dy;
        }

        // Спавн новых платформ сверху
        let topY = plats.reduce((m, p) => Math.min(m, p.y), H);
        while (topY > -40) {
          const gap = 46 + Math.random() * Math.min(34, 18 + heightScore / 220);
          topY -= gap;
          const r = Math.random();
          const kind: Plat['kind'] =
            heightScore > 400 && r < 0.22
              ? 'move'
              : heightScore > 700 && r < 0.36
                ? 'fragile'
                : r > 0.88
                  ? 'spring'
                  : 'norm';
          const x = 14 + Math.random() * (W - 86);
          plats.push({
            x,
            y: topY,
            w: 62,
            kind,
            vx: kind === 'move' ? (Math.random() < 0.5 ? 1.8 : -1.8) : 0,
          });
          if (Math.random() < 0.28) {
            coins.push({ x: x + 31, y: topY - 18 });
          }
        }
        for (let i = plats.length - 1; i >= 0; i--) if (plats[i].y > H + 30) plats.splice(i, 1);
        for (let i = coins.length - 1; i >= 0; i--) if (coins[i].y > H + 30) coins.splice(i, 1);

        const totalScore = Math.floor(heightScore / 2.2) + bonusScore;
        setScore(totalScore);

        if (py > H + 26) {
          void endGame(totalScore);
          return;
        }

        // Отрисовка
        ctx.fillStyle = '#0B1120';
        ctx.fillRect(0, 0, W, H);

        // Тонкая сетка на фоне
        ctx.strokeStyle = 'rgba(198,212,240,0.05)';
        ctx.lineWidth = 1;
        for (let gx = 0; gx < W; gx += 34) {
          ctx.beginPath();
          ctx.moveTo(gx, 0);
          ctx.lineTo(gx, H);
          ctx.stroke();
        }

        // Платформы
        for (const p of plats) {
          if (p.broken) continue;
          ctx.fillStyle =
            p.kind === 'spring'
              ? '#43D99B'
              : p.kind === 'move'
                ? '#62A8FF'
                : p.kind === 'fragile'
                  ? '#FF6C81'
                  : '#D2AC6E';
          ctx.beginPath();
          ctx.roundRect(p.x, p.y, p.w, 9, 4.5);
          ctx.fill();
          if (p.kind === 'spring') {
            ctx.fillStyle = '#EFF3F9';
            ctx.fillRect(p.x + p.w / 2 - 8, p.y - 4, 16, 4);
          }
        }

        // Монетки
        for (const c of coins) {
          if (c.taken) continue;
          ctx.fillStyle = '#F0D9A8';
          ctx.beginPath();
          ctx.arc(c.x, c.y, 7.5, 0, Math.PI * 2);
          ctx.fill();
          ctx.strokeStyle = '#8F6B33';
          ctx.lineWidth = 1.5;
          ctx.stroke();
        }

        // Игрок (золотая фишка с глазками)
        ctx.fillStyle = '#F0D9A8';
        ctx.beginPath();
        ctx.arc(px, py, 13, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = '#B98F4F';
        ctx.lineWidth = 2.5;
        ctx.stroke();
        ctx.fillStyle = '#0B1120';
        ctx.beginPath();
        ctx.arc(px - 4, py - 2, 2.2, 0, Math.PI * 2);
        ctx.arc(px + 4, py - 2, 2.2, 0, Math.PI * 2);
        ctx.fill();

        rafId = requestAnimationFrame(step);
      };
      rafId = requestAnimationFrame(step);
      return;
    }

    if (mode === 'tower') {
      // Башня Мерканта (Stack Tower)
      interface Block {
        x: number;
        w: number;
        y: number;
        hue: number;
      }
      const blocks: Block[] = [{ x: W / 2 - 75, w: 150, y: H - 36, hue: 38 }];
      let curW = 150;
      let curX = 20;
      let dir = 1;
      let speed = 2.4;
      let floors = 0;
      let camY = 0;
      let lastTs = performance.now();
      let flash = 0;

      const dropBlock = () => {
        const top = blocks[blocks.length - 1];
        const left = Math.max(curX, top.x);
        const right = Math.min(curX + curW, top.x + top.w);
        const overlap = right - left;
        if (overlap <= 4) {
          void endGame(floors);
          return false;
        }
        const perfect = Math.abs(curX - top.x) <= 4;
        const newX = perfect ? top.x : left;
        const newW = perfect ? top.w : overlap;
        if (perfect) flash = 18;
        floors += 1;
        setScore(floors);
        blocks.push({ x: newX, w: newW, y: top.y - 24, hue: 38 + (floors * 11) % 180 });
        curW = newW;
        curX = dir > 0 ? 10 : W - curW - 10;
        speed = Math.min(6.4, 2.4 + floors * 0.14);
        if (blocks.length * 24 > H * 0.58) {
          camY += 24;
        }
        return true;
      };

      const step = (now: number) => {
        if (phase() !== 'playing') return;
        const dt = Math.min(2.2, Math.max(0.4, (now - lastTs) / 16.67));
        lastTs = now;

        if (tapTrigger) {
          tapTrigger = false;
          if (!dropBlock()) return;
        }

        curX += dir * speed * dt;
        if (curX <= 4) {
          curX = 4;
          dir = 1;
        } else if (curX + curW >= W - 4) {
          curX = W - 4 - curW;
          dir = -1;
        }

        ctx.fillStyle = '#0B1120';
        ctx.fillRect(0, 0, W, H);

        for (const b of blocks) {
          const sy = b.y + camY;
          if (sy > H + 30) continue;
          ctx.fillStyle = `hsl(${b.hue}, 58%, 60%)`;
          ctx.beginPath();
          ctx.roundRect(b.x, sy, b.w, 22, 4);
          ctx.fill();
        }

        const activeY = blocks[blocks.length - 1].y - 24 + camY;
        ctx.fillStyle = '#F0D9A8';
        ctx.beginPath();
        ctx.roundRect(curX, activeY, curW, 22, 4);
        ctx.fill();

        if (flash > 0) {
          flash -= 1;
          ctx.fillStyle = '#43D99B';
          ctx.font = 'bold 14px sans-serif';
          ctx.textAlign = 'center';
          ctx.fillText('ИДЕАЛЬНО!', W / 2, 34);
        }

        rafId = requestAnimationFrame(step);
      };
      rafId = requestAnimationFrame(step);
      return;
    }

    // Ловец артефактов (Catcher — 30 секунд)
    interface Drop {
      x: number;
      y: number;
      vy: number;
      kind: 'coin' | 'gem' | 'star' | 'bomb';
    }
    const drops: Drop[] = [];
    let basketX = W / 2;
    let pts = 0;
    let lives = 3;
    let spawnAcc = 0;
    const tEnd = performance.now() + 30_000;
    let lastTs = performance.now();

    const step = (now: number) => {
      if (phase() !== 'playing') return;
      const dt = Math.min(2.2, Math.max(0.4, (now - lastTs) / 16.67));
      lastTs = now;

      const secLeft = Math.max(0, Math.ceil((tEnd - now) / 1000));
      if (secLeft <= 0 || lives <= 0) {
        void endGame(pts);
        return;
      }

      if (pointerX !== null) {
        basketX = Math.max(32, Math.min(W - 32, pointerX));
      } else if (leftHeld && !rightHeld) {
        basketX = Math.max(32, basketX - 6 * dt);
      } else if (rightHeld && !leftHeld) {
        basketX = Math.min(W - 32, basketX + 6 * dt);
      }

      spawnAcc += dt;
      if (spawnAcc >= 24) {
        spawnAcc = 0;
        const r = Math.random();
        const kind: Drop['kind'] = r < 0.2 ? 'bomb' : r < 0.32 ? 'star' : r < 0.56 ? 'gem' : 'coin';
        drops.push({
          x: 18 + Math.random() * (W - 36),
          y: -14,
          vy: 2.8 + Math.random() * 2.2,
          kind,
        });
      }

      for (let i = drops.length - 1; i >= 0; i--) {
        const d = drops[i];
        d.y += d.vy * dt;
        if (d.y >= H - 46 && d.y <= H - 18 && Math.abs(d.x - basketX) < 34) {
          if (d.kind === 'bomb') lives -= 1;
          else if (d.kind === 'star') pts += 30;
          else if (d.kind === 'gem') pts += 15;
          else pts += 5;
          setScore(pts);
          drops.splice(i, 1);
          continue;
        }
        if (d.y > H + 20) drops.splice(i, 1);
      }

      ctx.fillStyle = '#0B1120';
      ctx.fillRect(0, 0, W, H);

      // Статус-строка сверху
      ctx.fillStyle = '#EFF3F9';
      ctx.font = 'bold 13px sans-serif';
      ctx.textAlign = 'left';
      ctx.fillText(`⏱ ${secLeft}с`, 12, 22);
      ctx.textAlign = 'right';
      ctx.fillText('❤️'.repeat(lives), W - 12, 22);

      for (const d of drops) {
        ctx.beginPath();
        ctx.arc(d.x, d.y, 10, 0, Math.PI * 2);
        ctx.fillStyle =
          d.kind === 'bomb'
            ? '#FF6C81'
            : d.kind === 'star'
              ? '#B48CFF'
              : d.kind === 'gem'
                ? '#43D99B'
                : '#F0D9A8';
        ctx.fill();
        if (d.kind === 'bomb') {
          ctx.fillStyle = '#0B1120';
          ctx.font = 'bold 11px sans-serif';
          ctx.textAlign = 'center';
          ctx.fillText('✕', d.x, d.y + 4);
        }
      }

      // Сундук
      ctx.fillStyle = '#D2AC6E';
      ctx.beginPath();
      ctx.roundRect(basketX - 30, H - 36, 60, 18, 6);
      ctx.fill();
      ctx.fillStyle = '#6E4C21';
      ctx.fillRect(basketX - 30, H - 28, 60, 4);

      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
  };

  const begin = async () => {
    if (busy()) return;
    setBusy(true);
    setLastReward(null);
    setScore(0);
    pointerX = null;
    tapTrigger = false;
    try {
      const res = await startMinigame(game());
      activeRunId = res.run_id;
      setPhase('playing');
      requestAnimationFrame(() => runLoop(game()));
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось запустить игру', 'err');
    }
    setBusy(false);
  };

  const selectGame = (id: MinigameId) => {
    if (phase() === 'playing') return;
    setGame(id);
    setPhase('idle');
    setScore(0);
    setLastReward(null);
  };

  const updatePointer = (clientX: number) => {
    if (!canvasRef) return;
    const rect = canvasRef.getBoundingClientRect();
    pointerX = ((clientX - rect.left) / rect.width) * W;
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === 'ArrowLeft' || e.key === 'a' || e.key === 'A') leftHeld = true;
    if (e.key === 'ArrowRight' || e.key === 'd' || e.key === 'D') rightHeld = true;
    if (e.key === ' ' && phase() === 'playing' && game() === 'tower') {
      e.preventDefault();
      tapTrigger = true;
    }
  };
  const onKeyUp = (e: KeyboardEvent) => {
    if (e.key === 'ArrowLeft' || e.key === 'a' || e.key === 'A') leftHeld = false;
    if (e.key === 'ArrowRight' || e.key === 'd' || e.key === 'D') rightHeld = false;
  };

  onMount(() => {
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    onCleanup(() => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    });
  });

  return (
    <div class="page">
      <Card tight class="mb12">
        <div class="flex between mb6">
          <span class="small dim">Заработок в мини-играх сегодня</span>
          <span class="num small" style={{ color: 'var(--gold-2)' }}>
            {summary() ? `${fmt(summary()!.daily_earned_cr)} / ${fmt(summary()!.daily_cap_cr)} CR` : '…'}
          </span>
        </div>
        <ProgressBar value={dailyPct()} />
      </Card>

      <div class="seg mb12">
        <button classList={{ on: game() === 'jump' }} onClick={() => selectGame('jump')}>
          Дудл Джамп
        </button>
        <button classList={{ on: game() === 'tower' }} onClick={() => selectGame('tower')}>
          Башня
        </button>
        <button classList={{ on: game() === 'catcher' }} onClick={() => selectGame('catcher')}>
          Ловец
        </button>
      </div>

      <Card class="card-tight">
        <div class="flex between mb8">
          <div>
            <div style={{ 'font-weight': 700, 'font-size': '14px' }}>{GAME_META[game()].title}</div>
            <div class="small dim">{GAME_META[game()].rewardNote}</div>
          </div>
          <div class="end">
            <div class="num" style={{ 'font-size': '18px', 'font-weight': 700, color: 'var(--gold-2)' }}>
              {fmt(score())}
            </div>
            <div class="small dim">рекорд {fmt(Math.max(bestForCurrent(), score()))}</div>
          </div>
        </div>

        <div style={{ position: 'relative', display: 'flex', 'justify-content': 'center' }}>
          <canvas
            ref={canvasRef}
            width={W}
            height={H}
            style={{
              width: '100%',
              'max-width': '340px',
              'aspect-ratio': `${W} / ${H}`,
              'border-radius': '14px',
              border: '1px solid var(--line-2)',
              background: '#0B1120',
              'touch-action': 'none',
            }}
            onPointerDown={(e) => {
              if (phase() === 'playing' && game() === 'tower') {
                tapTrigger = true;
              } else {
                updatePointer(e.clientX);
              }
            }}
            onPointerMove={(e) => {
              if (e.buttons > 0 || e.pointerType === 'touch') updatePointer(e.clientX);
            }}
            onPointerUp={() => {
              pointerX = null;
            }}
            onPointerCancel={() => {
              pointerX = null;
            }}
          />

          <Show when={phase() !== 'playing'}>
            <div
              style={{
                position: 'absolute',
                inset: 0,
                display: 'flex',
                'flex-direction': 'column',
                'align-items': 'center',
                'justify-content': 'center',
                padding: '20px',
                'text-align': 'center',
                background: 'rgba(7, 11, 20, 0.72)',
                'border-radius': '14px',
              }}
            >
              <IconDice size={30} />
              <div class="mt8" style={{ 'font-weight': 700, 'font-size': '16px' }}>
                {phase() === 'over' ? `Счёт: ${fmt(score())}` : GAME_META[game()].title}
              </div>
              <Show when={phase() === 'over' && lastReward() !== null}>
                <div class="mt6 num" style={{ color: 'var(--green)', 'font-weight': 700 }}>
                  {lastReward()! > 0 ? `+${fmt(lastReward()!)} CR` : 'Лимит CR на сегодня исчерпан'}
                </div>
              </Show>
              <div class="small muted mt8 mb16" style={{ 'max-width': '250px', 'line-height': 1.45 }}>
                {GAME_META[game()].subtitle}
              </div>
              <Button variant="primary" disabled={busy()} onClick={begin}>
                {busy() ? 'Запуск…' : phase() === 'over' ? 'Сыграть ещё' : 'Старт'}
              </Button>
            </div>
          </Show>
        </div>

        {/* Кнопки управления для Jump и Catcher */}
        <Show when={phase() === 'playing' && game() !== 'tower'}>
          <div class="flex g8 mt10">
            <button
              type="button"
              class="btn btn-soft grow"
              style={{ 'touch-action': 'none', 'user-select': 'none' }}
              onPointerDown={() => {
                pointerX = null;
                leftHeld = true;
              }}
              onPointerUp={() => (leftHeld = false)}
              onPointerLeave={() => (leftHeld = false)}
              onPointerCancel={() => (leftHeld = false)}
            >
              ◀ Влево
            </button>
            <button
              type="button"
              class="btn btn-soft grow"
              style={{ 'touch-action': 'none', 'user-select': 'none' }}
              onPointerDown={() => {
                pointerX = null;
                rightHeld = true;
              }}
              onPointerUp={() => (rightHeld = false)}
              onPointerLeave={() => (rightHeld = false)}
              onPointerCancel={() => (rightHeld = false)}
            >
              Вправо ▶
            </button>
          </div>
        </Show>
      </Card>

      <Show when={leadersForCurrent().length > 0}>
        <div class="sec mt16">
          <h2>Топ игроков</h2>
        </div>
        <Card class="card-tight">
          <For each={leadersForCurrent()}>
            {(row, idx) => (
              <div class="row">
                <span class="ico" style={{ width: '24px', color: idx() === 0 ? 'var(--gold)' : 'var(--tx-3)' }}>
                  <IconTrophy size={15} />
                </span>
                <span class="grow small">{idx() + 1}. {row.username}</span>
                <span class="num small" style={{ color: 'var(--gold-2)' }}>{fmt(row.best_score)}</span>
              </div>
            )}
          </For>
        </Card>
      </Show>
    </div>
  );
}
