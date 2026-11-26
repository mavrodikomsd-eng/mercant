/// Векторные арты предметов MERCANT (viewBox -4 -4 72 72 с безопасным полем вокруг 64×64).
/// Каждый экземпляр получает уникальные ID градиентов (createUniqueId), чтобы <defs> не конфликтовали между карточками.
import { createUniqueId, type JSX } from 'solid-js';

export interface ArtProps {
  size?: number;
  class?: string;
}

type ArtComp = (p: ArtProps) => JSX.Element;

interface ArtPalette {
  gold: string;
  steel: string;
  wood: string;
  pearl: string;
  coin: string;
  uid: string;
}

function Frame(props: {
  class?: string;
  size?: number;
  render: (pal: ArtPalette) => JSX.Element;
}) {
  const uid = createUniqueId();
  const idGold = `${uid}-gold`;
  const idSteel = `${uid}-steel`;
  const idWood = `${uid}-wood`;
  const idPearl = `${uid}-pearl`;
  const idCoin = `${uid}-coin`;

  const pal: ArtPalette = {
    gold: `url(#${idGold})`,
    steel: `url(#${idSteel})`,
    wood: `url(#${idWood})`,
    pearl: `url(#${idPearl})`,
    coin: `url(#${idCoin})`,
    uid,
  };

  return (
    <svg
      class={props.class}
      width={props.size ?? 40}
      height={props.size ?? 40}
      viewBox="-4 -4 72 72"
      preserveAspectRatio="xMidYMid meet"
      fill="none"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={idGold} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="#F4E3BC" />
          <stop offset="0.55" stop-color="#D2AC6E" />
          <stop offset="1" stop-color="#8F6B33" />
        </linearGradient>
        <linearGradient id={idSteel} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="#46587A" />
          <stop offset="1" stop-color="#202C42" />
        </linearGradient>
        <linearGradient id={idWood} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color="#8A5A34" />
          <stop offset="1" stop-color="#5C3A1E" />
        </linearGradient>
        <linearGradient id={idPearl} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="#F4F7FB" />
          <stop offset="1" stop-color="#AFC0DA" />
        </linearGradient>
        <radialGradient id={idCoin} cx="0.35" cy="0.3" r="1">
          <stop offset="0" stop-color="#F4E3BC" />
          <stop offset="0.6" stop-color="#D2AC6E" />
          <stop offset="1" stop-color="#9C7738" />
        </radialGradient>
      </defs>
      {props.render(pal)}
    </svg>
  );
}

/* ---------- Хронограф «Меридиан» ---------- */
const WatchArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="24" y="2" width="16" height="13" rx="4" fill="#2A3850" />
        <rect x="24" y="49" width="16" height="13" rx="4" fill="#2A3850" />
        <rect x="26" y="4" width="4" height="9" rx="2" fill="#3D4E6E" />
        <rect x="34" y="51" width="4" height="9" rx="2" fill="#3D4E6E" />
        <circle cx="32" cy="32" r="17" fill={c.gold} />
        <circle cx="32" cy="32" r="13" fill="#0F1626" />
        <rect x="31" y="21.5" width="2" height="5" rx="1" fill={c.gold} />
        <rect x="31" y="37.5" width="2" height="5" rx="1" fill={c.gold} />
        <rect x="21.5" y="31" width="5" height="2" rx="1" fill={c.gold} />
        <rect x="37.5" y="31" width="5" height="2" rx="1" fill={c.gold} />
        <path d="M32 32V25.5" stroke="#F0D9A8" stroke-width="2" stroke-linecap="round" />
        <path d="m32 32 4.6 2.8" stroke="#F0D9A8" stroke-width="2" stroke-linecap="round" />
        <circle cx="32" cy="32" r="1.8" fill="#F0D9A8" />
        <rect x="48" y="29.5" width="4.5" height="5" rx="1.3" fill={c.gold} />
      </>
    )}
  />
);

/* ---------- Машинка «Ундервуд-5» ---------- */
const TypewriterArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="19" y="4" width="26" height="13" rx="2" fill="#E9E4D4" />
        <rect x="22" y="7" width="20" height="1.8" rx="0.9" fill="#B7B0A0" />
        <rect x="22" y="11" width="14" height="1.8" rx="0.9" fill="#B7B0A0" />
        <rect x="11" y="17" width="42" height="6" rx="3" fill="#3A4A66" />
        <path d="M14 23h36a4 4 0 0 1 4 4v9a11 11 0 0 1-11 11H21a11 11 0 0 1-11-11V27a4 4 0 0 1 4-4Z" fill={c.steel} />
        <circle cx="12" cy="26" r="3.2" fill={c.gold} />
        <circle cx="52" cy="26" r="3.2" fill={c.gold} />
        <circle cx="22" cy="31" r="2.3" fill="#E9E4D4" />
        <circle cx="30" cy="31" r="2.3" fill="#E9E4D4" />
        <circle cx="38" cy="31" r="2.3" fill="#E9E4D4" />
        <circle cx="46" cy="31" r="2.3" fill="#E9E4D4" />
        <circle cx="26" cy="36" r="2.3" fill="#E9E4D4" />
        <circle cx="34" cy="36" r="2.3" fill="#E9E4D4" />
        <circle cx="42" cy="36" r="2.3" fill="#E9E4D4" />
        <rect x="24" y="42" width="16" height="3.4" rx="1.7" fill="#E9E4D4" />
      </>
    )}
  />
);

/* ---------- Приёмник «Рекорд-68» ---------- */
const RadioArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M51 13 59 4" stroke={c.gold} stroke-width="2" stroke-linecap="round" />
        <circle cx="59" cy="4" r="2" fill={c.gold} />
        <rect x="8" y="13" width="48" height="38" rx="6" fill={c.wood} />
        <rect x="12" y="17" width="40" height="30" rx="4" fill="#3A2A18" />
        <rect x="16" y="22" width="13" height="1.8" rx="0.9" fill="#C9B18A" />
        <rect x="16" y="26" width="13" height="1.8" rx="0.9" fill="#C9B18A" />
        <rect x="16" y="30" width="13" height="1.8" rx="0.9" fill="#C9B18A" />
        <rect x="16" y="34" width="13" height="1.8" rx="0.9" fill="#C9B18A" />
        <rect x="16" y="38" width="13" height="1.8" rx="0.9" fill="#C9B18A" />
        <circle cx="43" cy="27" r="7.5" fill="#E9E4D4" />
        <path d="M43 27 47.5 23" stroke="#E05565" stroke-width="1.8" stroke-linecap="round" />
        <circle cx="43" cy="27" r="1.4" fill="#5C3A1E" />
        <circle cx="38" cy="41" r="3" fill={c.gold} />
        <circle cx="48" cy="41" r="3" fill={c.gold} />
        <rect x="16" y="51" width="6" height="5" rx="1.5" fill="#3A2A18" />
        <rect x="42" y="51" width="6" height="5" rx="1.5" fill="#3A2A18" />
      </>
    )}
  />
);

/* ---------- Бинокль «БПЦ-7» ---------- */
const BinocularArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="13" y="10" width="15" height="40" rx="7.5" fill={c.steel} />
        <rect x="36" y="10" width="15" height="40" rx="7.5" fill={c.steel} />
        <rect x="15" y="13" width="11" height="4" rx="2" fill="#0B1220" />
        <rect x="38" y="13" width="11" height="4" rx="2" fill="#0B1220" />
        <ellipse cx="20.5" cy="18" rx="5.5" ry="2.6" fill="#62A8FF" opacity="0.75" />
        <ellipse cx="43.5" cy="18" rx="5.5" ry="2.6" fill="#62A8FF" opacity="0.75" />
        <rect x="25" y="22" width="14" height="7" rx="3.5" fill="#8FA0BC" />
        <rect x="15" y="44" width="11" height="6" rx="3" fill="#0B1220" />
        <rect x="38" y="44" width="11" height="6" rx="3" fill="#0B1220" />
        <circle cx="32" cy="10" r="2.5" fill={c.gold} />
      </>
    )}
  />
);

/* ---------- Плеер «Электроника» ---------- */
const PlayerArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M47 14 58 5" stroke="#8FA0BC" stroke-width="2" stroke-linecap="round" />
        <circle cx="58" cy="5" r="2" fill="#8FA0BC" />
        <rect x="12" y="14" width="40" height="40" rx="8" fill={c.steel} />
        <circle cx="23" cy="27" r="2" fill="#C9D4E4" />
        <circle cx="30" cy="27" r="2" fill="#C9D4E4" />
        <circle cx="37" cy="27" r="2" fill="#C9D4E4" />
        <circle cx="23" cy="34" r="2" fill="#C9D4E4" />
        <circle cx="30" cy="34" r="2" fill="#C9D4E4" />
        <circle cx="37" cy="34" r="2" fill="#C9D4E4" />
        <circle cx="45" cy="30" r="7" fill={c.gold} />
        <circle cx="45" cy="30" r="2" fill="#202C42" />
        <rect x="19" y="44" width="9" height="5" rx="2" fill="#E9E4D4" />
        <rect x="31" y="44" width="9" height="5" rx="2" fill="#E9E4D4" />
        <rect x="26" y="8" width="12" height="4" rx="2" fill="#3D4E6E" />
      </>
    )}
  />
);

/* ---------- Автомобили ---------- */
function CarArt(props: { body: string; dark: string }) {
  return (p: ArtProps) => (
    <Frame
      {...p}
      render={() => (
        <>
          <path d="M12 33c1.6-3 4.5-4.6 8-5l5.5-8.5C27 17.4 29.3 16 32 16h10c2.7 0 5 1.4 6.5 3.5L54 28c4.5 1 6 3.4 6 6v8a3 3 0 0 1-3 3H9a3 3 0 0 1-3-3v-5c0-1.8 2-3.4 6-4Z" fill={props.body} />
          <path d="M28 20h6v8H22.5Z" fill={props.dark} />
          <path d="M37 20h5.5L48 28h-11Z" fill={props.dark} />
          <rect x="8" y="36" width="50" height="2.4" rx="1.2" fill="#C9D4E4" opacity="0.85" />
          <circle cx="17" cy="47" r="7" fill="#0B0F16" />
          <circle cx="17" cy="47" r="3" fill="#9AA7BC" />
          <circle cx="47" cy="47" r="7" fill="#0B0F16" />
          <circle cx="47" cy="47" r="3" fill="#9AA7BC" />
          <rect x="55" y="30" width="6" height="3.4" rx="1.7" fill="#F0D9A8" />
          <rect x="3" y="30" width="6" height="3.4" rx="1.7" fill="#FF6C81" />
        </>
      )}
    />
  );
}

/* ---------- Коллекционные карточки ---------- */
function makeCard(
  frame: (c: ArtPalette) => string,
  content: (c: ArtPalette) => JSX.Element,
): ArtComp {
  return (p: ArtProps) => (
    <Frame
      {...p}
      render={(c) => {
        const f = frame(c);
        return (
          <>
            <rect x="14" y="5" width="36" height="54" rx="5" fill="#0C1425" stroke={f} stroke-width="1.8" />
            <rect x="17" y="8" width="30" height="48" rx="3.5" fill="none" stroke={f} stroke-width="0.8" opacity="0.55" />
            {content(c)}
          </>
        );
      }}
    />
  );
}

const ArcticCardArt = makeCard(
  () => '#62A8FF',
  (c) => {
    const bgId = `${c.uid}-arc`;
    return (
      <>
        <defs>
          <linearGradient id={bgId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#1B3350" />
            <stop offset="1" stop-color="#0C1830" />
          </linearGradient>
        </defs>
        <rect x="17" y="8" width="30" height="48" rx="3.5" fill={`url(#${bgId})`} />
        <path d="M17 44 L26 32 L32 39 L39 30 L47 41 V56 H17 Z" fill="#DCE8F5" opacity="0.9" />
        <path d="M17 51 L24 43 L31 49 L39 42 L47 50 V56 H17 Z" fill="#9FB9D8" />
        <path d="m32 15 1.4 3.4 3.6.5-2.7 2.4.8 3.5-3.1-1.7-3.1 1.7.8-3.5-2.7-2.4 3.6-.5Z" fill="#F4E3BC" />
        <circle cx="22" cy="22" r="1" fill="#DCE8F5" />
        <circle cx="42" cy="18" r="1" fill="#DCE8F5" />
        <circle cx="40" cy="27" r="0.9" fill="#DCE8F5" />
      </>
    );
  },
);

const CometCardArt = makeCard(
  (c) => c.gold,
  (c) => {
    const bgId = `${c.uid}-com`;
    return (
      <>
        <defs>
          <linearGradient id={bgId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#14102B" />
            <stop offset="1" stop-color="#0C1425" />
          </linearGradient>
        </defs>
        <rect x="17" y="8" width="30" height="48" rx="3.5" fill={`url(#${bgId})`} />
        <path d="M22 18 44 40" stroke="#F0D9A8" stroke-width="1.6" opacity="0.45" />
        <path d="M26 20 44 38" stroke="#F0D9A8" stroke-width="2.6" opacity="0.28" />
        <circle cx="43" cy="39" r="4" fill={c.gold} />
        <circle cx="43" cy="39" r="1.8" fill="#F6E7C1" />
        <circle cx="24" cy="24" r="1.1" fill="#F0D9A8" />
        <circle cx="36" cy="30" r="0.9" fill="#F0D9A8" />
        <circle cx="26" cy="34" r="0.9" fill="#F0D9A8" />
        <circle cx="38" cy="48" r="0.9" fill="#F0D9A8" />
      </>
    );
  },
);

const AuroraCardArt = makeCard(
  () => '#43D99B',
  (c) => {
    const bgId = `${c.uid}-aur`;
    return (
      <>
        <defs>
          <linearGradient id={bgId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#0A1626" />
            <stop offset="1" stop-color="#0D2030" />
          </linearGradient>
        </defs>
        <rect x="17" y="8" width="30" height="48" rx="3.5" fill={`url(#${bgId})`} />
        <path d="M17 30c8-6 14 2 30-8v6c-14 10-22 2-30 8Z" fill="#43D99B" opacity="0.5" />
        <path d="M17 38c8-6 14 2 30-8v5c-14 10-22 2-30 8Z" fill="#43D99B" opacity="0.3" />
        <path d="M17 24c8-6 14 2 30-8v5c-14 10-22 2-30 8Z" fill="#9FF0CF" opacity="0.35" />
        <path d="M17 52 L26 42 L32 48 L39 40 L47 49 V56 H17 Z" fill="#1E3450" />
        <circle cx="24" cy="20" r="1" fill="#EFF3F9" />
        <circle cx="40" cy="16" r="0.9" fill="#EFF3F9" />
        <circle cx="44" cy="24" r="0.9" fill="#EFF3F9" />
      </>
    );
  },
);

/* ---------- Червонец 1976 ---------- */
const CoinArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <circle cx="32" cy="32" r="21" fill={c.coin} />
        <circle cx="32" cy="32" r="21" stroke="#8F6B33" stroke-width="1.6" stroke-dasharray="2 2.6" />
        <circle cx="32" cy="32" r="15.5" stroke="#8F6B33" stroke-width="1.2" fill="none" />
        <path d="m32 24 2.35 4.76 5.25.76-3.8 3.7.9 5.23-4.7-2.47-4.7 2.47.9-5.23-3.8-3.7 5.25-.76Z" fill="#8F6B33" />
        <path d="M20 18a17 17 0 0 1 10-5" stroke="#F6E7C1" stroke-width="1.6" stroke-linecap="round" opacity="0.8" />
      </>
    )}
  />
);

/* ---------- Колье «Аврора» ---------- */
const PearlsArt = (p: ArtProps) => {
  const pearls: [number, number][] = [
    [14, 18], [17, 26], [22, 33], [28, 38], [32, 40], [36, 38], [42, 33], [47, 26], [50, 18],
  ];
  return (
    <Frame
      {...p}
      render={(c) => (
        <>
          {pearls.map(([x, y]) => (
            <>
              <circle cx={x} cy={y} r="4.1" fill={c.pearl} />
              <circle cx={x - 1.1} cy={y - 1.3} r="1" fill="#FFFFFF" opacity="0.9" />
            </>
          ))}
          <circle cx="12" cy="15" r="2.2" fill={c.gold} />
          <circle cx="52" cy="15" r="2.2" fill={c.gold} />
        </>
      )}
    />
  );
};

/* ---------- Компас «Вега» ---------- */
const CompassArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <circle cx="32" cy="32" r="20" fill={c.gold} />
        <circle cx="32" cy="32" r="15" fill="#E9E4D4" />
        <rect x="31" y="19" width="2" height="3.6" rx="1" fill="#5C3A1E" />
        <rect x="31" y="41.4" width="2" height="3.6" rx="1" fill="#5C3A1E" />
        <rect x="19" y="31" width="3.6" height="2" rx="1" fill="#5C3A1E" />
        <rect x="41.4" y="31" width="3.6" height="2" rx="1" fill="#5C3A1E" />
        <path d="M32 30 36.5 44 32 41 27.5 44Z" fill="#E05565" />
        <path d="M32 30 27.5 20 32 23 36.5 20Z" fill="#2A3850" />
        <circle cx="32" cy="32" r="1.8" fill={c.gold} />
        <circle cx="32" cy="9" r="3.4" stroke={c.gold} stroke-width="2.4" fill="none" />
      </>
    )}
  />
);

/* ---------- Осколок метеорита ---------- */
const MeteoriteArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M14 10h6M10 18h6M18 6h4" stroke="#B48CFF" stroke-width="1.8" stroke-linecap="round" opacity="0.55" />
        <path d="M24 18 46 22l10 12-6 16-22 6-12-12Z" fill={c.steel} stroke="#B48CFF" stroke-width="1.2" />
        <circle cx="36" cy="34" r="4.5" fill="#12192A" />
        <circle cx="30" cy="28" r="2.8" fill="#12192A" />
        <circle cx="46" cy="44" r="3.2" fill="#12192A" />
        <circle cx="28" cy="24" r="2" fill="#8FA0BC" opacity="0.5" />
      </>
    )}
  />
);

/* ---------- Плакат «Космос-75» ---------- */
const PosterArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="12" y="5" width="40" height="54" rx="3" fill="#E9E4D4" />
        <rect x="15" y="8" width="34" height="48" rx="1.5" fill="#12203A" />
        <ellipse cx="32" cy="30" rx="14" ry="5" stroke="#8FA0BC" stroke-width="1.2" stroke-dasharray="3 3" fill="none" />
        <path d="M32 12c3 3.6 4.4 7.6 4.4 11.4 0 4-1.5 7.4-4.4 10.6-2.9-3.2-4.4-6.6-4.4-10.6 0-3.8 1.4-7.8 4.4-11.4Z" fill="#E05565" />
        <circle cx="32" cy="24" r="2.2" fill="#E9E4D4" />
        <path d="M28.8 32.4 26 37l3-1ZM35.2 32.4 38 37l-3-1Z" fill="#E05565" />
        <path d="M30.6 34.6c0 3 .6 5.4 1.4 7 .8-1.6 1.4-4 1.4-7Z" fill={c.gold} />
        <circle cx="24" cy="16" r="1" fill="#EFF3F9" />
        <circle cx="42" cy="20" r="1" fill="#EFF3F9" />
        <circle cx="40" cy="42" r="1" fill="#EFF3F9" />
        <rect x="15" y="48" width="34" height="8" rx="1.5" fill="#E05565" />
        <path d="m32 50 1.1 2.3 2.6.4-1.9 1.8.5 2.5-2.3-1.2-2.3 1.2.5-2.5-1.9-1.8 2.6-.4Z" fill="#E9E4D4" />
      </>
    )}
  />
);

/* ---------- Портфель «Дипломат» ---------- */
const BriefcaseArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M24 20v-4a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v4" stroke="#5C3A1E" stroke-width="3.4" fill="none" />
        <rect x="8" y="20" width="48" height="32" rx="7" fill={c.wood} />
        <rect x="12" y="24" width="40" height="24" rx="4.5" stroke="#3A2A18" stroke-width="1.2" stroke-dasharray="3 2.4" fill="none" />
        <path d="M32 24v24" stroke="#3A2A18" stroke-width="1.6" />
        <rect x="26" y="32" width="4.6" height="6" rx="1.4" fill={c.gold} />
        <rect x="33.4" y="32" width="4.6" height="6" rx="1.4" fill={c.gold} />
        <rect x="10" y="34" width="4" height="4" rx="1.6" fill="#3A2A18" />
        <rect x="50" y="34" width="4" height="4" rx="1.6" fill="#3A2A18" />
      </>
    )}
  />
);

/* ---------- Фляга / Термос ---------- */
const FlaskArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="27" y="6" width="10" height="7" rx="2" fill={c.gold} />
        <rect x="29" y="13" width="6" height="4" fill="#8FA0BC" />
        <rect x="16" y="17" width="32" height="39" rx="12" fill={c.steel} />
        <rect x="20" y="23" width="24" height="24" rx="8" fill="#172338" />
        <path d="M25 35h14M32 28v14" stroke={c.gold} stroke-width="2" stroke-linecap="round" opacity="0.85" />
      </>
    )}
  />
);

const ThermosArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M23 11h18l2 8H21l2-8Z" fill={c.gold} />
        <rect x="20" y="19" width="24" height="37" rx="5" fill="#9E3B42" />
        <rect x="20" y="26" width="24" height="6" fill={c.pearl} />
        <rect x="23" y="53" width="18" height="4" rx="2" fill={c.steel} />
      </>
    )}
  />
);

/* ---------- Кассета / Винил / Граммофон ---------- */
const CassetteArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="6" y="16" width="52" height="32" rx="4" fill={c.steel} />
        <rect x="11" y="20" width="42" height="16" rx="2" fill="#E9E4D4" />
        <rect x="15" y="24" width="34" height="8" rx="4" fill="#172338" />
        <circle cx="22" cy="28" r="3" fill={c.gold} />
        <circle cx="42" cy="28" r="3" fill={c.gold} />
        <path d="M16 48 20 40h24l4 8H16Z" fill="#0F1626" />
      </>
    )}
  />
);

const VinylArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="6" y="10" width="52" height="44" rx="5" fill={c.wood} />
        <circle cx="30" cy="32" r="17" fill="#0B1220" />
        <circle cx="30" cy="32" r="13" stroke="#2D3C58" stroke-width="1" fill="none" />
        <circle cx="30" cy="32" r="6" fill={c.gold} />
        <circle cx="30" cy="32" r="2" fill="#0B1220" />
        <path d="M51 16v18l-8 5" stroke={c.pearl} stroke-width="2.5" stroke-linecap="round" fill="none" />
        <circle cx="51" cy="16" r="3" fill={c.gold} />
      </>
    )}
  />
);

const GramophoneArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="10" y="40" width="36" height="14" rx="3" fill={c.wood} />
        <ellipse cx="28" cy="40" rx="14" ry="3.5" fill="#172338" />
        <path d="M40 38c6-4 8-12 6-18" stroke={c.gold} stroke-width="3" fill="none" />
        <path d="M46 20 26 8c-4 6-4 14 2 18l18-6Z" fill={c.gold} />
        <ellipse cx="26" cy="17" rx="4" ry="9" transform="rotate(-18 26 17)" fill="#8F6B33" />
      </>
    )}
  />
);

/* ---------- Будильник / Фотокамера / Мотороллер ---------- */
const AlarmArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <circle cx="17" cy="15" r="7" fill={c.gold} />
        <circle cx="47" cy="15" r="7" fill={c.gold} />
        <circle cx="32" cy="35" r="18" fill={c.steel} />
        <circle cx="32" cy="35" r="14" fill="#E9E4D4" />
        <path d="M32 35V25M32 35l7 4" stroke="#0F1626" stroke-width="2.4" stroke-linecap="round" />
        <path d="M18 51l-4 6M46 51l4 6" stroke={c.gold} stroke-width="3" stroke-linecap="round" />
      </>
    )}
  />
);

const CameraArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="18" y="12" width="16" height="6" rx="2" fill={c.steel} />
        <rect x="8" y="18" width="48" height="32" rx="5" fill="#1A2538" />
        <rect x="8" y="18" width="48" height="8" rx="3" fill={c.pearl} opacity="0.85" />
        <circle cx="32" cy="36" r="11" fill={c.steel} />
        <circle cx="32" cy="36" r="7.5" fill="#0B1220" />
        <circle cx="30" cy="34" r="2.5" fill="#62A8FF" opacity="0.8" />
        <circle cx="48" cy="22" r="2.2" fill={c.gold} />
      </>
    )}
  />
);

const ScooterArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <circle cx="17" cy="46" r="8" fill="#131B2A" stroke={c.pearl} stroke-width="2" />
        <circle cx="47" cy="46" r="8" fill="#131B2A" stroke={c.pearl} stroke-width="2" />
        <path d="M12 40c2-12 12-12 20-8h10l4-14h6" stroke="#5EB0A5" stroke-width="5" stroke-linecap="round" fill="none" />
        <rect x="20" y="25" width="14" height="5" rx="2.5" fill={c.wood} />
        <circle cx="48" cy="20" r="3" fill={c.gold} />
      </>
    )}
  />
);

/* ---------- Книга / Манускрипт / Кубок / Самовар / Факел ---------- */
const BookArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="13" y="10" width="38" height="44" rx="4" fill="#23416E" />
        <rect x="13" y="10" width="8" height="44" rx="2" fill="#162946" />
        <rect x="25" y="18" width="20" height="12" rx="2" fill={c.gold} opacity="0.9" />
        <rect x="25" y="36" width="16" height="2.5" rx="1" fill="#E9E4D4" opacity="0.7" />
      </>
    )}
  />
);

const ScrollArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="14" y="14" width="36" height="36" rx="3" fill="#E9D8B4" />
        <rect x="10" y="10" width="44" height="8" rx="4" fill={c.gold} />
        <rect x="10" y="46" width="44" height="8" rx="4" fill={c.gold} />
        <path d="M22 25h20M22 32h16M22 39h12" stroke="#7A5629" stroke-width="2.2" stroke-linecap="round" />
        <circle cx="43" cy="39" r="4" fill="#C4454D" />
      </>
    )}
  />
);

const TrophyCupArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M18 14h28v13a14 14 0 0 1-28 0V14Z" fill={c.gold} />
        <path d="M18 17h-5a4 4 0 0 0 0 8h5M46 17h5a4 4 0 0 1 0 8h-5" stroke={c.gold} stroke-width="3" fill="none" />
        <rect x="29" y="40" width="6" height="9" fill={c.gold} />
        <rect x="21" y="49" width="22" height="6" rx="2" fill={c.wood} />
      </>
    )}
  />
);

const SamovarArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="26" y="7" width="12" height="7" rx="2" fill={c.gold} />
        <ellipse cx="32" cy="29" rx="14" ry="15" fill={c.gold} />
        <path d="M18 23c-6 0-6 10 0 10M46 23c6 0 6 10 0 10" stroke="#8F6B33" stroke-width="2.6" fill="none" />
        <rect x="27" y="44" width="10" height="7" fill="#8F6B33" />
        <rect x="21" y="51" width="22" height="5" rx="2" fill={c.gold} />
      </>
    )}
  />
);

const TorchArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M32 6c7 7 9 14 0 20-9-6-7-13 0-20Z" fill="#FF8C3B" />
        <path d="M32 12c3.5 4 4.5 8 0 12-4.5-4-3.5-8 0-12Z" fill="#FFE082" />
        <path d="M23 26h18l-5 29h-8l-5-29Z" fill={c.pearl} />
        <rect x="22" y="26" width="20" height="4" rx="2" fill={c.gold} />
      </>
    )}
  />
);

/* ---------- Скрипка / Медальон / Шкатулка ---------- */
const ViolinArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M30 8h4v14h-4z" fill={c.wood} />
        <ellipse cx="32" cy="30" rx="10" ry="9" fill={c.wood} />
        <ellipse cx="32" cy="43" rx="13" ry="11" fill={c.wood} />
        <path d="M32 10v38" stroke={c.gold} stroke-width="1.5" />
        <rect x="27" y="42" width="10" height="2.5" rx="1" fill="#0F1626" />
      </>
    )}
  />
);

const LocketArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M20 6l12 12 12-12" stroke={c.gold} stroke-width="2" fill="none" />
        <circle cx="32" cy="36" r="16" fill={c.gold} />
        <circle cx="32" cy="36" r="11" fill="#1B3B73" />
        <path d="m32 28 2.4 5 5.4.8-3.9 3.8.9 5.4-4.8-2.5-4.8 2.5.9-5.4-3.9-3.8 5.4-.8Z" fill={c.pearl} />
      </>
    )}
  />
);

const JewelBoxArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M12 24c0-9 40-9 40 0H12Z" fill="#7D2948" />
        <rect x="10" y="24" width="44" height="24" rx="4" fill="#5A1C33" />
        <rect x="10" y="24" width="44" height="4" fill={c.gold} />
        <circle cx="32" cy="33" r="4" fill={c.gold} />
        <circle cx="20" cy="48" r="3" fill={c.gold} />
        <circle cx="44" cy="48" r="3" fill={c.gold} />
      </>
    )}
  />
);

/* ---------- ГО и выживание ---------- */
const GasMaskArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <ellipse cx="32" cy="30" rx="18" ry="22" fill={c.steel} />
        <circle cx="24" cy="24" r="7" fill="#172338" />
        <circle cx="40" cy="24" r="7" fill="#172338" />
        <circle cx="24" cy="24" r="5" fill="#2A3D5C" />
        <circle cx="40" cy="24" r="5" fill="#2A3D5C" />
        <ellipse cx="32" cy="40" rx="6" ry="8" fill="#4A5D3A" />
        <path d="M28 48v8h8v-8" fill="#4A5D3A" />
      </>
    )}
  />
);

const RespiratorArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <ellipse cx="32" cy="34" rx="16" ry="12" fill="#E9E4D4" />
        <ellipse cx="32" cy="34" rx="12" ry="8" fill={c.steel} />
        <path d="M20 30h24" stroke="#8FA0BC" stroke-width="1" />
        <path d="M20 34h24" stroke="#8FA0BC" stroke-width="1" />
        <path d="M20 38h24" stroke="#8FA0BC" stroke-width="1" />
        <path d="M18 28c-4-6-2-14 2-16M46 28c4-6 2-14-2-16" stroke={c.pearl} stroke-width="2" fill="none" />
      </>
    )}
  />
);

const FirstAidArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="14" y="18" width="36" height="28" rx="4" fill="#D4601A" />
        <rect x="14" y="18" width="36" height="6" rx="4" fill="#B84E12" />
        <rect x="28" y="28" width="8" height="12" rx="1" fill="#E9E4D4" />
        <rect x="26" y="32" width="12" height="4" rx="1" fill="#E9E4D4" />
      </>
    )}
  />
);

const ArmbandArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="10" y="20" width="44" height="24" rx="6" fill="#B82020" />
        <rect x="14" y="26" width="36" height="12" rx="2" fill="#E9E4D4" />
        <text x="32" y="36" text-anchor="middle" font-size="8" font-weight="700" fill="#B82020">ГО</text>
      </>
    )}
  />
);

const BagArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M22 14h20v4H22z" fill={c.steel} />
        <rect x="16" y="18" width="32" height="34" rx="4" fill="#6B6244" />
        <rect x="20" y="24" width="24" height="4" rx="1" fill="#574F38" />
        <circle cx="32" cy="44" r="3" fill={c.gold} />
      </>
    )}
  />
);

const ChemPacketArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="16" y="14" width="32" height="38" rx="2" fill="#A8A8A8" />
        <rect x="20" y="20" width="24" height="12" rx="1" fill="#E9E4D4" />
        <text x="32" y="30" text-anchor="middle" font-size="7" font-weight="700" fill="#B82020">ИПП</text>
        <rect x="20" y="38" width="24" height="8" rx="1" fill="#8FA0BC" />
      </>
    )}
  />
);

const PamphletArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="12" y="12" width="40" height="40" rx="2" fill="#E9E4D4" />
        <path d="M32 12v40" stroke="#D4D0C0" stroke-width="1" />
        <circle cx="32" cy="28" r="8" fill="none" stroke="#B82020" stroke-width="2" />
        <path d="M28 28l4-4 4 4" stroke="#B82020" stroke-width="2" fill="none" stroke-linecap="round" />
        <rect x="18" y="40" width="28" height="3" rx="1" fill="#8FA0BC" />
        <rect x="20" y="44" width="24" height="2" rx="1" fill="#8FA0BC" />
      </>
    )}
  />
);

const ShelterSignArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="10" y="16" width="44" height="32" rx="3" fill="#2060B0" />
        <rect x="14" y="20" width="36" height="24" rx="2" fill="#E9E4D4" />
        <path d="M22 36l10-12 10 12H22Z" fill="#2060B0" />
        <rect x="30" y="30" width="4" height="6" fill="#2060B0" />
      </>
    )}
  />
);

const BandageArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="14" y="20" width="36" height="24" rx="6" fill="#6B6244" />
        <rect x="20" y="26" width="24" height="12" rx="4" fill="#E9E4D4" />
        <rect x="28" y="22" width="8" height="20" rx="4" fill="#E9E4D4" />
      </>
    )}
  />
);

const ShovelArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="30" y="8" width="4" height="34" rx="1" fill={c.wood} />
        <path d="M22 42h20l-2 16H24l-2-16Z" fill={c.steel} />
        <path d="M24 42h16" stroke={c.gold} stroke-width="1.5" />
      </>
    )}
  />
);

const DosimeterArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="14" y="14" width="36" height="36" rx="6" fill="#4A5D3A" />
        <circle cx="32" cy="28" r="10" fill="#172338" />
        <circle cx="32" cy="28" r="8" fill="#1A2D1A" />
        <path d="M32 22v6l4 3" stroke={c.gold} stroke-width="1.5" stroke-linecap="round" />
        <rect x="20" y="42" width="24" height="4" rx="1" fill={c.steel} />
      </>
    )}
  />
);

const HazmatSuitArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <ellipse cx="32" cy="16" rx="8" ry="8" fill="#6B6244" />
        <rect x="20" y="24" width="24" height="28" rx="4" fill="#6B6244" />
        <rect x="16" y="28" width="8" height="18" rx="3" fill="#6B6244" />
        <rect x="40" y="28" width="8" height="18" rx="3" fill="#6B6244" />
        <ellipse cx="32" cy="14" rx="6" ry="5" fill="#2A3D5C" opacity="0.7" />
      </>
    )}
  />
);

const SirenArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="28" y="40" width="8" height="16" rx="2" fill={c.steel} />
        <path d="M18 24c0-10 28-10 28 0l4 16H14l4-16Z" fill="#B82020" />
        <ellipse cx="32" cy="24" rx="6" ry="4" fill="#172338" />
        <rect x="30" y="10" width="4" height="14" rx="2" fill={c.steel} />
      </>
    )}
  />
);

const HelmetArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <ellipse cx="32" cy="30" rx="22" ry="14" fill="#4A5D3A" />
        <ellipse cx="32" cy="26" rx="18" ry="12" fill="#5C6E48" />
        <ellipse cx="32" cy="24" rx="14" ry="8" fill="#4A5D3A" />
        <path d="M14 34c0 8 36 8 36 0" stroke="#6B6244" stroke-width="2" fill="none" />
        <circle cx="32" cy="22" r="2" fill={c.gold} opacity="0.6" />
      </>
    )}
  />
);

const ChemKitArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="12" y="18" width="40" height="28" rx="3" fill="#4A5D3A" />
        <rect x="12" y="18" width="40" height="6" fill="#3A4D2E" />
        <circle cx="22" cy="34" r="3" fill={c.gold} />
        <circle cx="32" cy="34" r="3" fill="#B82020" />
        <circle cx="42" cy="34" r="3" fill="#2060B0" />
        <rect x="18" y="40" width="28" height="2" rx="1" fill={c.steel} />
      </>
    )}
  />
);

const WalkieTalkieArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="20" y="18" width="24" height="36" rx="4" fill="#4A5D3A" />
        <rect x="30" y="6" width="3" height="14" rx="1" fill={c.steel} />
        <rect x="24" y="22" width="16" height="10" rx="2" fill="#172338" />
        <circle cx="28" cy="40" r="3" fill={c.steel} />
        <circle cx="36" cy="40" r="3" fill={c.steel} />
        <circle cx="32" cy="46" r="3" fill="#B82020" />
      </>
    )}
  />
);

const MedicBagArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="10" y="22" width="44" height="28" rx="5" fill="#6B6244" />
        <path d="M22 22v-6a4 4 0 014-4h12a4 4 0 014 4v6" fill="none" stroke="#574F38" stroke-width="3" />
        <rect x="28" y="30" width="8" height="12" rx="1" fill="#E9E4D4" />
        <rect x="26" y="34" width="12" height="4" rx="1" fill="#E9E4D4" />
      </>
    )}
  />
);

const CableReelArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <ellipse cx="32" cy="32" rx="18" ry="18" fill={c.steel} />
        <ellipse cx="32" cy="32" rx="12" ry="12" fill="#172338" />
        <ellipse cx="32" cy="32" rx="6" ry="6" fill={c.steel} />
        <circle cx="32" cy="32" r="2" fill={c.gold} />
        <path d="M14 32H8M56 32h-6" stroke={c.steel} stroke-width="3" stroke-linecap="round" />
      </>
    )}
  />
);

const FieldPhoneArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="12" y="16" width="40" height="32" rx="4" fill="#4A5D3A" />
        <rect x="16" y="20" width="14" height="8" rx="2" fill="#172338" />
        <circle cx="42" cy="24" r="6" fill={c.steel} />
        <circle cx="42" cy="24" r="3" fill="#172338" />
        <rect x="16" y="34" width="32" height="4" rx="2" fill={c.steel} />
        <rect x="16" y="40" width="32" height="4" rx="2" fill={c.steel} />
      </>
    )}
  />
);

const MegaphoneArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <path d="M14 28h8l24-10v28L22 36H14V28Z" fill={c.steel} />
        <rect x="10" y="26" width="8" height="12" rx="2" fill="#4A5D3A" />
        <ellipse cx="46" cy="32" rx="6" ry="14" fill="#8FA0BC" opacity="0.4" />
        <rect x="20" y="38" width="4" height="10" rx="1" fill={c.steel} />
      </>
    )}
  />
);

const FVUArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="14" y="12" width="36" height="40" rx="4" fill="#4A5D3A" />
        <circle cx="32" cy="26" r="10" fill={c.steel} />
        <circle cx="32" cy="26" r="7" fill="#172338" />
        <path d="M28 26l4-4 4 4M28 30l4-4 4 4" stroke={c.gold} stroke-width="1.5" fill="none" stroke-linecap="round" />
        <rect x="18" y="42" width="28" height="6" rx="2" fill={c.steel} />
      </>
    )}
  />
);

const BunkerPanelArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="6" y="10" width="52" height="44" rx="4" fill={c.steel} />
        <rect x="10" y="14" width="20" height="14" rx="2" fill="#172338" />
        <circle cx="40" cy="18" r="4" fill="#B82020" />
        <circle cx="50" cy="18" r="3" fill="#2A8D2A" />
        <rect x="10" y="32" width="8" height="4" rx="1" fill={c.gold} />
        <rect x="22" y="32" width="8" height="4" rx="1" fill={c.gold} />
        <rect x="34" y="32" width="8" height="4" rx="1" fill={c.gold} />
        <rect x="46" y="32" width="8" height="4" rx="1" fill={c.gold} />
        <rect x="10" y="42" width="44" height="6" rx="2" fill="#172338" />
        <rect x="14" y="44" width="12" height="2" rx="1" fill="#2A8D2A" />
      </>
    )}
  />
);

const BlastDoorArt = (p: ArtProps) => (
  <Frame
    {...p}
    render={(c) => (
      <>
        <rect x="8" y="8" width="48" height="48" rx="6" fill={c.steel} />
        <circle cx="32" cy="32" r="16" fill="#8FA0BC" />
        <circle cx="32" cy="32" r="12" fill={c.steel} />
        <path d="M32 20v24M20 32h24" stroke="#172338" stroke-width="2" />
        <circle cx="32" cy="32" r="4" fill={c.gold} />
        <circle cx="14" cy="14" r="3" fill="#172338" />
        <circle cx="50" cy="14" r="3" fill="#172338" />
        <circle cx="14" cy="50" r="3" fill="#172338" />
        <circle cx="50" cy="50" r="3" fill="#172338" />
      </>
    )}
  />
);

/* ---------- Подбор арта по названию ---------- */

const BY_NAME: [RegExp, ArtComp][] = [
  [/хронограф|секундамер|наручные|ракета/, WatchArt],
  [/будильник|слава/, AlarmArt],
  [/ундервуд|машинк|пишущ|зингер/, TypewriterArt],
  [/приёмник|приемник|рекорд|радио/, RadioArt],
  [/граммофон/, GramophoneArt],
  [/пластинк|проигрывател|вега/, VinylArt],
  [/кассет|магнитофон|романтик/, CassetteArt],
  [/фотоаппарат|смена|кинокамера|красногорск/, CameraArt],
  [/бинокль/, BinocularArt],
  [/плеер|электроника/, PlayerArt],
  [/волга|газ-21/, CarArt({ body: '#D8C9A8', dark: '#16233A' })],
  [/победа/, CarArt({ body: '#93A5B8', dark: '#1A2536' })],
  [/чайка|газ-13/, CarArt({ body: '#2C3B57', dark: '#0B1220' })],
  [/мотороллер|вятка/, ScooterArt],
  [/арктик/, ArcticCardArt],
  [/галлея|комет/, CometCardArt],
  [/сияни|тунгуск/, AuroraCardArt],
  [/червонец|монет|полтинник/, CoinArt],
  [/колье|жемчуг|ожерель/, PearlsArt],
  [/компас|секстант/, CompassArt],
  [/метеорит|осколок/, MeteoriteArt],
  [/плакат|космос-75/, PosterArt],
  [/портфель|дипломат/, BriefcaseArt],
  [/фляга/, FlaskArt],
  [/термос/, ThermosArt],
  [/книга/, BookArt],
  [/манускрипт/, ScrollArt],
  [/кубок|спартакиада/, TrophyCupArt],
  [/самовар/, SamovarArt],
  [/факел/, TorchArt],
  [/скрипк/, ViolinArt],
  [/медальон|жетон/, LocketArt],
  [/шкатулк|фаберже/, JewelBoxArt],
  [/противогаз|гп-5|гп-7|пмк|ип-5/, GasMaskArt],
  [/респиратор|лепесток/, RespiratorArt],
  [/аптечк|аи-2/, FirstAidArt],
  [/повязка.*го|повязка.*гражд/, ArmbandArt],
  [/противогазная сумка/, BagArt],
  [/ипп-8|противохим/, ChemPacketArt],
  [/памятка/, PamphletArt],
  [/знак.*укрытие|укрытие/, ShelterSignArt],
  [/ппи|перевязочн/, BandageArt],
  [/лопатк|мпл/, ShovelArt],
  [/дозиметр|дп-5|ид-1|дп-22/, DosimeterArt],
  [/костюм.*л-1|озк|защитн.*костюм/, HazmatSuitArt],
  [/сирена/, SirenArt],
  [/каска|сш-68|шлем/, HelmetArt],
  [/впхр|химразвед/, ChemKitArt],
  [/радиостанция|р-105|р-159/, WalkieTalkieArt],
  [/санинструктор/, MedicBagArt],
  [/катушка|п-274/, CableReelArt],
  [/телефон.*та-57|та-57/, FieldPhoneArt],
  [/мегафон|эм-2/, MegaphoneArt],
  [/фву|фильтровентиляц/, FVUArt],
  [/бункер|пульт.*бункер/, BunkerPanelArt],
  [/герметичн.*дверь|бд-4/, BlastDoorArt],
  [/ушанка|кокард/, HelmetArt],
  [/фонарь|сигнал-78/, SirenArt],
  [/термокостюм|арктика-м/, HazmatSuitArt],
  [/сейф-тайник|полярн/, BunkerPanelArt],
];

export function itemArt(name: string): ArtComp | undefined {
  const n = (name ?? '').toLowerCase();
  for (const [re, art] of BY_NAME) {
    if (re.test(n)) return art;
  }
  return undefined;
}
