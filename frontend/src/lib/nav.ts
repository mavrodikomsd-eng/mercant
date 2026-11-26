/// Навигация между экранами. App регистрирует реальный обработчик,
/// страницы вызывают go('/path') — браузерный back тоже работает.

type NavFn = (path: string) => void;

let handler: NavFn = (p) => {
  window.location.hash = p;
};

export function setNavHandler(fn: NavFn): void {
  handler = fn;
}

export function go(path: string): void {
  handler(path);
  window.scrollTo({ top: 0 });
}

/** Вернуться назад по истории (кнопка «назад» в топбаре). */
export function back(): void {
  window.history.back();
}
