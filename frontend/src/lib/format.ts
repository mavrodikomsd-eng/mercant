/// Форматирование чисел и дат (ru-RU).

export function fmt(n: number): string {
  return Math.round(n).toLocaleString('ru-RU');
}

export function fmtCR(n: number): string {
  return `${fmt(n)} CR`;
}

export function fmtSigned(n: number): string {
  return `${n >= 0 ? '+' : '−'}${fmt(Math.abs(n))}`;
}

/** «5 мин назад», «3 ч назад», «вчера», «12 ноя» */
export function timeAgo(iso: string): string {
  const d = new Date(iso).getTime();
  if (Number.isNaN(d)) return '';
  const diff = Date.now() - d;
  const min = Math.floor(diff / 60000);
  if (min < 1) return 'только что';
  if (min < 60) return `${min} мин назад`;
  const h = Math.floor(min / 60);
  if (h < 24) return `${h} ч назад`;
  const days = Math.floor(h / 24);
  if (days === 1) return 'вчера';
  if (days < 7) return `${days} дн назад`;
  return new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
}

/** Остаток времени «1 дн 4 ч» / «5 ч 12 мин» / «34 мин» */
export function timeLeft(iso: string): string {
  const diff = new Date(iso).getTime() - Date.now();
  if (Number.isNaN(diff) || diff <= 0) return 'завершено';
  const min = Math.floor(diff / 60000);
  const days = Math.floor(min / 1440);
  const hours = Math.floor((min % 1440) / 60);
  const mins = min % 60;
  if (days > 0) return `${days} дн ${hours} ч`;
  if (hours > 0) return `${hours} ч ${mins} мин`;
  return `${mins} мин`;
}

/** Часы в игре: «45 мин» / «2,5 ч» / «17 ч» */
export function fmtHours(h: number | undefined | null): string {
  if (!Number.isFinite(h ?? NaN) || (h ?? 0) <= 0) return '0 ч';
  if (h! < 1) return `${Math.round(h! * 60)} мин`;
  if (h! < 10) return `${h!.toFixed(1).replace('.', ',')} ч`;
  return `${Math.round(h!)} ч`;
}

export function initials(name: string | null | undefined): string {
  const s = (name ?? '').trim();
  if (!s) return 'И';
  return s.slice(0, 1).toUpperCase();
}

const CONDITIONS: Record<string, string> = {
  new: 'Новое',
  fine: 'Отличное',
  worn: 'Есть следы',
  damaged: 'Повреждено',
};

export function conditionLabel(c: string | null | undefined): string {
  return CONDITIONS[(c ?? '').toLowerCase()] ?? c ?? '';
}
