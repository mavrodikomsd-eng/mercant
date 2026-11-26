/// Подбор иконки предмета по названию (в демо у предметов нет картинок).
import type { JSX } from 'solid-js';
import {
  IconBag,
  IconBox,
  IconCar,
  IconClock,
  IconCoin,
  IconCompass,
  IconGem,
  IconImage,
  IconMonitor,
  IconSparkle,
  IconStar,
  type IconProps,
} from './icons';

type IconComp = (p: IconProps) => JSX.Element;

export function itemIcon(name: string): IconComp {
  const n = name.toLowerCase();
  if (/(часы|хронограф|секундамер)/.test(n)) return IconClock;
  if (/карта/.test(n)) return IconStar;
  if (/(червонец|монет|золот)/.test(n)) return IconCoin;
  if (/(волга|победа|модель|кэб|карета)/.test(n)) return IconCar;
  if (/компас/.test(n)) return IconCompass;
  if (/(колье|жемчуг|ожерель|браслет)/.test(n)) return IconGem;
  if (/(плакат|картин|открытк|гравюр)/.test(n)) return IconImage;
  if (/(портфель|сумк|чемодан)/.test(n)) return IconBag;
  if (/(осколок|метеорит|артефакт|реликв|статуэтк)/.test(n)) return IconSparkle;
  if (/(бинокль|приёмник|приемник|плеер|электроника|машинка|радио|телевизор)/.test(n)) return IconMonitor;
  return IconBox;
}
