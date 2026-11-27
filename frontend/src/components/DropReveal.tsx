import { For, Show } from 'solid-js';
import { Button, ItemGlyph, Sheet } from './index';
import { rarityClass, rarityLabel } from '../lib/rarity';

const CONFETTI_COLORS = ['#FFB545', '#43D99B', '#62A8FF', '#B48CFF', '#FF6C81', '#F0D9A8'];

export interface DropRevealItem {
  name: string;
  rarity: string;
  subtitle?: string;
  isLimited?: boolean;
}

export function DropReveal(props: {
  open: boolean;
  title: string;
  item: DropRevealItem | null;
  onClose: () => void;
}) {
  return (
    <Sheet open={props.open} title={props.title} onClose={props.onClose}>
      <Show when={props.item} keyed>
        {(r) => (
          <div class={`center case-win-stage ${rarityClass(r.rarity)}`}>
            <div class="confetti-box">
              <For each={Array.from({ length: 18 }, (_, i) => i)}>
                {(i) => (
                  <span
                    class="confetti-p"
                    style={{
                      left: `${5 + ((i * 19) % 90)}%`,
                      background: CONFETTI_COLORS[i % CONFETTI_COLORS.length],
                      'animation-delay': `${(i % 6) * 0.08}s`,
                    }}
                  />
                )}
              </For>
            </div>
            <div class="case-win-icon">
              <ItemGlyph name={r.name} size={52} />
            </div>
            <div style={{ 'font-weight': 800, 'font-size': '18px' }}>{r.name}</div>
            <div class="flex g8 mt8" style={{ 'justify-content': 'center' }}>
              <span class="chip-tag">{rarityLabel(r.rarity)}</span>
              <Show when={r.isLimited}>
                <span class="chip-tag" style={{ '--rc': 'var(--gold)' }}>Лимит</span>
              </Show>
            </div>
            <div class="small dim mt10">{r.subtitle ?? 'Предмет уже добавлен в твой инвентарь!'}</div>
            <Button variant="primary" block class="mt16" onClick={props.onClose}>
              Забрать
            </Button>
          </div>
        )}
      </Show>
    </Sheet>
  );
}
