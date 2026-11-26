import { For } from 'solid-js';
import { toastList } from '../stores/toast';
import { IconAlert, IconCheck, IconInfo } from '../lib/icons';

export function Toasts() {
  return (
    <For each={toastList()}>
      {(t) => (
        <div class={`toast ${t.kind}`}>
          <span class="toast-ico">
            {t.kind === 'ok' ? <IconCheck size={17} /> : t.kind === 'err' ? <IconAlert size={17} /> : <IconInfo size={17} />}
          </span>
          <span>{t.text}</span>
        </div>
      )}
    </For>
  );
}
