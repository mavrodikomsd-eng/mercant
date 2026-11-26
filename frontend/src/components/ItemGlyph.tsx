import type { JSX } from 'solid-js';
import { itemArt } from '../lib/itemArt';
import { itemIcon } from '../lib/itemIcon';

/** Картинка предмета: авторский векторный арт, а для неизвестных предметов — моно-линейная иконка. */
export function ItemGlyph(props: { name: string; size?: number; class?: string }): JSX.Element {
  const Art = itemArt(props.name);
  if (Art) {
    return <Art size={props.size ?? 40} class={props.class} />;
  }
  const I = itemIcon(props.name);
  return <I size={props.size ?? 24} class={props.class} />;
}
