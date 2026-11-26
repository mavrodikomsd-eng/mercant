import { Show } from 'solid-js';
import type { JSX } from 'solid-js';

export function Card(props: {
  hero?: boolean;
  tight?: boolean;
  flat?: boolean;
  class?: string;
  onClick?: () => void;
  children?: JSX.Element;
}) {
  return (
    <div
      class={[
        'card',
        props.hero ? 'card-hero' : '',
        props.tight ? 'card-tight' : '',
        props.flat ? 'card-flat' : '',
        props.class ?? '',
      ]
        .filter(Boolean)
        .join(' ')}
      onClick={props.onClick}
    >
      {props.children}
    </div>
  );
}

/** Заголовок секции + факультативная ссылка-действие. */
export function Section(props: { title: string; link?: string; onLink?: () => void; children?: JSX.Element }) {
  return (
    <>
      <div class="sec">
        <h2>{props.title}</h2>
        <Show when={props.link}>
          <button class="sec-link" onClick={props.onLink}>
            {props.link}
          </button>
        </Show>
      </div>
      {props.children}
    </>
  );
}
