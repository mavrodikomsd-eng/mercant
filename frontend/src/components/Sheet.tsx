import { Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { IconClose } from '../lib/icons';

export function Sheet(props: {
  open: boolean;
  title?: string;
  onClose: () => void;
  children: JSX.Element;
}) {
  return (
    <Show when={props.open}>
      <div class="sheet-backdrop" onClick={props.onClose} />
      <div class="sheet" role="dialog" aria-modal="true">
        <div class="sheet-handle" />
        <Show when={props.title}>
          <div class="flex between mb12">
            <div class="sheet-title">{props.title}</div>
            <button class="icon-btn" onClick={props.onClose} aria-label="Закрыть">
              <IconClose size={15} />
            </button>
          </div>
        </Show>
        {props.children}
      </div>
    </Show>
  );
}
