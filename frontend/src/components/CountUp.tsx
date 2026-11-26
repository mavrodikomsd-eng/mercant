import { createEffect, createSignal, onCleanup, untrack } from 'solid-js';
import { fmt } from '../lib/format';

/** Число, которое «докручивается» до нового значения. */
export function CountUp(props: { value: number; class?: string }) {
  const [shown, setShown] = createSignal(0);
  let raf = 0;

  createEffect(() => {
    const raw = props.value;
    const target = Number.isFinite(raw) ? Math.round(raw) : 0;
    const start = untrack(shown);
    if (start === target) return;

    cancelAnimationFrame(raf);
    let t0 = 0;
    const dur = 550;

    const step = (t: number) => {
      if (t0 === 0) t0 = t;
      const p = Math.max(0, Math.min(1, (t - t0) / dur));
      const e = 1 - Math.pow(1 - p, 3);
      setShown(Math.round(start + (target - start) * e));
      if (p < 1) {
        raf = requestAnimationFrame(step);
      } else {
        setShown(target);
      }
    };
    raf = requestAnimationFrame(step);
  });

  onCleanup(() => cancelAnimationFrame(raf));

  return <span class={props.class ?? undefined}>{fmt(shown())}</span>;
}
