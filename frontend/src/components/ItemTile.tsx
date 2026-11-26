import { conditionLabel, fmt } from '../lib/format';
import { rarityClass, rarityLabel } from '../lib/rarity';
import { ItemGlyph } from './ItemGlyph';

export function ItemTile(props: {
  name: string;
  rarity: string;
  price?: number | null;
  note?: string | null;
  onClick?: () => void;
}) {
  return (
    <button class={`tile ${rarityClass(props.rarity)}`} onClick={props.onClick}>
      <div class="tile-icon">
        <ItemGlyph name={props.name} size={40} />
      </div>
      <div class="tile-name">{props.name}</div>
      <div class="tile-meta">
        <span class="chip-tag">{rarityLabel(props.rarity)}</span>
        <span class="num small dim nowrap">
          {props.price != null ? fmt(props.price) : props.note != null ? conditionLabel(props.note) : ''}
        </span>
      </div>
    </button>
  );
}
