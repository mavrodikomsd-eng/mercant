import { Show } from 'solid-js';
import type { JSX } from 'solid-js';
import { IconBox } from '../lib/icons';

export function EmptyState(props: {
  icon?: JSX.Element;
  title: string;
  note: string;
  action?: JSX.Element;
}) {
  return (
    <div class="empty">
      <div class="empty-ico">{props.icon ?? <IconBox size={26} />}</div>
      <h3>{props.title}</h3>
      <p>{props.note}</p>
      <Show when={props.action}>{props.action}</Show>
    </div>
  );
}
