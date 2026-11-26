import { Show } from 'solid-js';
import { IconAlert } from '../lib/icons';
import { Button } from './Button';

export function ErrorState(props: { message: string; onRetry?: () => void }) {
  return (
    <div class="empty">
      <div class="empty-ico" style={{ color: 'var(--red)' }}>
        <IconAlert size={26} />
      </div>
      <h3>Не получилось загрузить</h3>
      <p>{props.message}</p>
      <Show when={props.onRetry}>
        <Button variant="soft" onClick={props.onRetry}>
          Повторить
        </Button>
      </Show>
    </div>
  );
}
