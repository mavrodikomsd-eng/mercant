import { For } from 'solid-js';
import { go } from '../lib/nav';
import { IconBox, IconHome, IconStore, IconUser, IconVault, type IconProps } from '../lib/icons';
import type { JSX } from 'solid-js';

interface TabDef {
  path: string;
  label: string;
  icon: (p: IconProps) => JSX.Element;
}

const TABS: TabDef[] = [
  { path: '/', label: 'Главная', icon: IconHome },
  { path: '/inventory', label: 'Инвентарь', icon: IconBox },
  { path: '/market', label: 'Рынок', icon: IconStore },
  { path: '/collections', label: 'Коллекции', icon: IconVault },
  { path: '/profile', label: 'Профиль', icon: IconUser },
];

export function TabBar(props: { current: string }) {
  const idx = () => {
    const i = TABS.findIndex((t) => t.path === props.current);
    return i < 0 ? 0 : i;
  };

  return (
    <nav class="tabbar">
      <div class="tabbar-ind" style={{ transform: `translateX(${idx() * 100}%)` }} />
      <For each={TABS}>
        {(t) => {
          const TabIcon = t.icon;
          return (
            <button
              class={`tab ${props.current === t.path ? 'on' : ''}`}
              onClick={() => go(t.path)}
              aria-label={t.label}
            >
              <TabIcon size={21} />
              <span>{t.label}</span>
            </button>
          );
        }}
      </For>
    </nav>
  );
}
