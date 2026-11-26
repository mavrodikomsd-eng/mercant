import { rarityClass, rarityLabel } from '../lib/rarity';

/** Чип редкости предмета (цвет наследует --rc от класса r-*). */
export function RarityChip(props: { rarity: string; class?: string }) {
  return (
    <span class={`chip-tag ${rarityClass(props.rarity)} ${props.class ?? ''}`}>
      {rarityLabel(props.rarity)}
    </span>
  );
}

// Псевдоним для совместимости
export const Badge = RarityChip;
