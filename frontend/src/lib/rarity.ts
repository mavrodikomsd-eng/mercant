/// Редкости предметов: подписи и CSS-классы.

export const RARITY_LABEL: Record<string, string> = {
  common: 'Обычный',
  uncommon: 'Необычный',
  rare: 'Редкий',
  epic: 'Эпический',
  legendary: 'Легендарный',
};

export const RARITIES = ['common', 'uncommon', 'rare', 'epic', 'legendary'] as const;

export type Rarity = (typeof RARITIES)[number];

/** CSS-класс редкости для tile/чипов (задаёт --rc). */
export function rarityClass(rarity: string | null | undefined): string {
  const r = (rarity ?? 'common').toLowerCase();
  return RARITIES.includes(r as Rarity) ? `r-${r}` : 'r-common';
}

export function rarityLabel(rarity: string | null | undefined): string {
  return RARITY_LABEL[(rarity ?? 'common').toLowerCase()] ?? 'Обычный';
}
