import { createSignal } from 'solid-js';

export type ToastKind = 'ok' | 'err' | 'info';

export interface ToastItem {
  id: number;
  kind: ToastKind;
  text: string;
}

const [toasts, setToasts] = createSignal<ToastItem[]>([]);
let seq = 0;

export function toast(text: string, kind: ToastKind = 'ok'): void {
  const id = ++seq;
  setToasts((list) => [...list.slice(-2), { id, kind, text }]);
  setTimeout(() => {
    setToasts((list) => list.filter((t) => t.id !== id));
  }, 3400);
}

export const toastList = toasts;
