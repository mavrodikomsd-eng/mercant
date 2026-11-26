/// Моно-линейные SVG-иконки MERCANT. Сетка 24, штрих 1.7, currentColor.
import type { JSX } from 'solid-js';

export interface IconProps {
  size?: number;
  class?: string;
}

function I(props: IconProps & { children: JSX.Element }) {
  return (
    <svg
      class={props.class}
      width={props.size ?? 22}
      height={props.size ?? 22}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {props.children}
    </svg>
  );
}

export const IconHome = (p: IconProps) => (
  <I {...p}><path d="M4.5 10.4 12 4.6l7.5 5.8V19a1.6 1.6 0 0 1-1.6 1.6h-3.7v-5.4h-4.4v5.4H6.1A1.6 1.6 0 0 1 4.5 19Z" /></I>
);

export const IconBox = (p: IconProps) => (
  <I {...p}><path d="M12 3.3 20 7.5v9L12 20.7 4 16.5v-9Z" /><path d="M4.3 7.6 12 11.7l7.7-4.1" /><path d="M12 11.7v8.8" /></I>
);

export const IconStore = (p: IconProps) => (
  <I {...p}><path d="M3.6 9.4 4.8 5a1 1 0 0 1 1-.8h12.4a1 1 0 0 1 1 .8l1.2 4.4" /><path d="M3.6 9.4h16.8" /><path d="M5 9.4V19a.8.8 0 0 0 .8.8h12.4a.8.8 0 0 0 .8-.8V9.4" /><path d="M9.7 19.8v-5.4h4.6v5.4" /></I>
);

export const IconVault = (p: IconProps) => (
  <I {...p}><rect x="4" y="4.5" width="16" height="15" rx="2.5" /><circle cx="12" cy="12" r="3.6" /><path d="M12 8.4V6.7M12 17.3v-1.7M15.6 12h1.7M6.7 12h1.7" /></I>
);

export const IconUser = (p: IconProps) => (
  <I {...p}><circle cx="12" cy="8.2" r="3.4" /><path d="M5.5 19.5c.6-3.3 3.3-5 6.5-5s5.9 1.7 6.5 5" /></I>
);

export const IconCoin = (p: IconProps) => (
  <I {...p}><circle cx="12" cy="12" r="8.2" /><path d="M14.9 9.3a3.7 3.7 0 1 0 0 5.4" /></I>
);

export const IconBell = (p: IconProps) => (
  <I {...p}><path d="M17.7 10.4a5.7 5.7 0 0 0-11.4 0c0 4.2-1.8 5.7-1.8 5.7h15s-1.8-1.5-1.8-5.7" /><path d="M10.2 19.2a2 2 0 0 0 3.6 0" /></I>
);

export const IconSearch = (p: IconProps) => (
  <I {...p}><circle cx="11" cy="11" r="6.2" /><path d="m19.5 19.5-3.4-3.4" /></I>
);

export const IconPlus = (p: IconProps) => (
  <I {...p}><path d="M12 5.5v13M5.5 12h13" /></I>
);

export const IconMinus = (p: IconProps) => (
  <I {...p}><path d="M5.5 12h13" /></I>
);

export const IconClose = (p: IconProps) => (
  <I {...p}><path d="m6 6 12 12M18 6 6 18" /></I>
);

export const IconCheck = (p: IconProps) => (
  <I {...p}><path d="m4.8 12.6 4.6 4.6 9.8-9.8" /></I>
);

export const IconChevronRight = (p: IconProps) => (
  <I {...p}><path d="m9.5 5.5 6.5 6.5-6.5 6.5" /></I>
);

export const IconChevronLeft = (p: IconProps) => (
  <I {...p}><path d="m14.5 5.5-6.5 6.5 6.5 6.5" /></I>
);

export const IconChevronDown = (p: IconProps) => (
  <I {...p}><path d="m5.5 9.5 6.5 6.5 6.5-6.5" /></I>
);

export const IconArrowUpRight = (p: IconProps) => (
  <I {...p}><path d="M7 17 17 7" /><path d="M9.8 7H17v7.2" /></I>
);

export const IconArrowDownLeft = (p: IconProps) => (
  <I {...p}><path d="M17 7 7 17" /><path d="M14.2 17H7V9.8" /></I>
);

export const IconSwap = (p: IconProps) => (
  <I {...p}><path d="M7 5.5 3.8 8.7 7 11.9" /><path d="M3.8 8.7H16" /><path d="m17 12.1 3.2 3.2-3.2 3.2" /><path d="M20.2 15.3H8" /></I>
);

export const IconFactory = (p: IconProps) => (
  <I {...p}><path d="M4.5 19.5h15" /><path d="M4.5 19.5v-9.7l5 3v-3l5 3V6.3l5-1.8v15" /></I>
);

export const IconTrophy = (p: IconProps) => (
  <I {...p}><path d="M8 4.5h8v4.8a4 4 0 0 1-8 0Z" /><path d="M8 5.7H5.3a2.7 2.7 0 0 0 2.9 4.5M16 5.7h2.7a2.7 2.7 0 0 1-2.9 4.5" /><path d="M12 13.3v3.2" /><path d="M8.5 19.5h7" /><path d="m10 16.5 3.5 3-3.5.1Z" /></I>
);

export const IconTarget = (p: IconProps) => (
  <I {...p}><circle cx="12" cy="12" r="7.5" /><circle cx="12" cy="12" r="3.6" /><path d="M12 12h.01" /></I>
);

export const IconSparkle = (p: IconProps) => (
  <I {...p}><path d="M12 4.5c.7 3.6 1.9 4.8 5.5 5.5-3.6.7-4.8 1.9-5.5 5.5-.7-3.6-1.9-4.8-5.5-5.5 3.6-.7 4.8-1.9 5.5-5.5Z" /><path d="M18.6 15.4c.3 1.7.9 2.3 2.6 2.6-1.7.3-2.3.9-2.6 2.6-.3-1.7-.9-2.3-2.6-2.6 1.7-.3 2.3-.9 2.6-2.6Z" /></I>
);

export const IconSliders = (p: IconProps) => (
  <I {...p}><path d="M5 7h8M17.6 7H19M5 17h2.4M12 17h7" /><circle cx="15.4" cy="7" r="2.2" /><circle cx="9.6" cy="17" r="2.2" /></I>
);

export const IconGem = (p: IconProps) => (
  <I {...p}><path d="M7.5 4.5h9L20.5 9 12 19.8 3.5 9Z" /><path d="M3.5 9h17" /><path d="M12 19.8 8.6 9l3.4-4.4L15.4 9Z" /></I>
);

export const IconWallet = (p: IconProps) => (
  <I {...p}><path d="M4 7.5A2.5 2.5 0 0 1 6.5 5h11A2.5 2.5 0 0 1 20 7.5v9a2.5 2.5 0 0 1-2.5 2.5h-11A2.5 2.5 0 0 1 4 16.5Z" /><path d="M15.6 12H20V9h-4.4a1.5 1.5 0 0 0 0 3Z" /></I>
);

export const IconClock = (p: IconProps) => (
  <I {...p}><circle cx="12" cy="12" r="8" /><path d="M12 7.5V12l3 2" /></I>
);

export const IconFilter = (p: IconProps) => (
  <I {...p}><path d="M4.5 6.5h15" /><path d="M7 12h10" /><path d="M10 17.5h4" /></I>
);

export const IconShield = (p: IconProps) => (
  <I {...p}><path d="M12 3.5 19 6v6.1c0 4.3-2.9 6.9-7 8.4-4.1-1.5-7-4.1-7-8.4V6Z" /><path d="m9.2 11.8 2 2 3.6-3.9" /></I>
);

export const IconStar = (p: IconProps) => (
  <I {...p}><path d="m12 4.2 2.3 4.9 5.2.7-3.8 3.7 1 5.2L12 16.2l-4.7 2.5 1-5.2-3.8-3.7 5.2-.7Z" /></I>
);

export const IconTag = (p: IconProps) => (
  <I {...p}><path d="M4.5 4.5h6.8l8.2 8.2a1.7 1.7 0 0 1 0 2.4l-4.4 4.4a1.7 1.7 0 0 1-2.4 0L4.5 11.3Z" /><circle cx="8.6" cy="8.6" r="1.2" /></I>
);

export const IconBag = (p: IconProps) => (
  <I {...p}><path d="M6 8h12l1 10.5A1.6 1.6 0 0 1 17.4 20H6.6A1.6 1.6 0 0 1 5 18.5Z" /><path d="M9 10.4V7a3 3 0 0 1 6 0v3.4" /></I>
);

export const IconCoins = (p: IconProps) => (
  <I {...p}><ellipse cx="9" cy="7.6" rx="5.5" ry="2.8" /><path d="M3.5 7.6v5c0 1.5 2.5 2.8 5.5 2.8 1 0 2-.1 2.8-.3" /><path d="M3.5 12.6v4c0 1.5 2.5 2.8 5.5 2.8 1 0 2-.1 2.8-.3" /><path d="M16.5 11.5c2.3.4 4 1.4 4 2.6 0 1-1.2 1.9-3 2.4" /><path d="M20.5 14.1v4.5c0 1.1-1.3 2.1-3.2 2.5" /></I>
);

export const IconAlert = (p: IconProps) => (
  <I {...p}><path d="M12 4.6 21 19.4H3Z" /><path d="M12 10.2v3.6" /><path d="M12 16.6h.01" /></I>
);

export const IconTrendUp = (p: IconProps) => (
  <I {...p}><path d="m4 16.5 5.5-5.5 3.5 3.5L19.5 8" /><path d="M14.6 8h4.9v4.9" /></I>
);

export const IconHistory = (p: IconProps) => (
  <I {...p}><path d="M4.6 12a7.4 7.4 0 1 1 2.1 5.2" /><path d="M4.6 12V7.7M4.6 12H9" /><path d="M12 8.6V12l2.4 1.7" /></I>
);

export const IconUsers = (p: IconProps) => (
  <I {...p}><circle cx="9" cy="8.5" r="3.2" /><path d="M3.5 19c.5-3 2.7-4.6 5.5-4.6s5 1.6 5.5 4.6" /><path d="M15.5 5.8a3.2 3.2 0 0 1 0 5.4" /><path d="M17.5 14.8c2 .6 3.2 2 3.5 4.2" /></I>
);

export const IconCrown = (p: IconProps) => (
  <I {...p}><path d="M5 17.2 4 7.6l4.9 2.9L12 5l3.1 5.5L20 7.6l-1 9.6Z" /><path d="M5.6 20.4h12.8" /></I>
);

export const IconCar = (p: IconProps) => (
  <I {...p}><path d="M5.3 13.4 6.9 8.9a2 2 0 0 1 1.9-1.3h6.4a2 2 0 0 1 1.9 1.3l1.6 4.5" /><path d="M4.6 13.4h14.8a1 1 0 0 1 1 1v3.4a1 1 0 0 1-1 1H4.6a1 1 0 0 1-1-1v-3.4a1 1 0 0 1 1-1Z" /><path d="M7.2 16.4h.01M16.8 16.4h.01" /></I>
);

export const IconCompass = (p: IconProps) => (
  <I {...p}><circle cx="12" cy="12" r="7.6" /><path d="m14.9 9.1-1.7 4.5-4.5 1.7 1.7-4.5Z" /></I>
);

export const IconMonitor = (p: IconProps) => (
  <I {...p}><rect x="4" y="5" width="16" height="11" rx="1.8" /><path d="M9.5 20h5M12 16.2V20" /></I>
);

export const IconImage = (p: IconProps) => (
  <I {...p}><rect x="4" y="5" width="16" height="14" rx="2" /><circle cx="9" cy="9.8" r="1.6" /><path d="m4.5 16.5 4.3-4.1 3.2 3 2.7-2.5 4.8 4.4" /></I>
);

export const IconPercent = (p: IconProps) => (
  <I {...p}><path d="m18.5 5.5-13 13" /><circle cx="7.6" cy="7.6" r="2.3" /><circle cx="16.4" cy="16.4" r="2.3" /></I>
);

export const IconLogout = (p: IconProps) => (
  <I {...p}><path d="M14 4.5H7A1.8 1.8 0 0 0 5.2 6.3v11.4A1.8 1.8 0 0 0 7 19.5h7" /><path d="m15.5 8.5 3.5 3.5-3.5 3.5" /><path d="M19 12H9.8" /></I>
);

export const IconInfo = (p: IconProps) => (
  <I {...p}><circle cx="12" cy="12" r="8" /><path d="M12 11.2v4.6" /><path d="M12 8h.01" /></I>
);

export const IconSend = (p: IconProps) => (
  <I {...p}><path d="m5 12 14.5-6.5L16 19.5l-3.4-5.3Z" /><path d="M12.6 14.2 19.5 5.5" /></I>
);

export const IconDice = (p: IconProps) => (
  <I {...p}>
    <rect x="4.5" y="4.5" width="15" height="15" rx="3.5" />
    <circle cx="9" cy="9" r="1.05" fill="currentColor" stroke="none" />
    <circle cx="12" cy="12" r="1.05" fill="currentColor" stroke="none" />
    <circle cx="15" cy="15" r="1.05" fill="currentColor" stroke="none" />
  </I>
);

export const IconLogoMark = (p: IconProps) => {
  const size = p.size ?? 26;
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="mercant-gold" x1="4" y1="3" x2="28" y2="29" gradientUnits="userSpaceOnUse">
          <stop offset="0" stop-color="#F4E3BC" />
          <stop offset="0.45" stop-color="#D2AC6E" />
          <stop offset="0.75" stop-color="#A97F3D" />
          <stop offset="1" stop-color="#E8CF9E" />
        </linearGradient>
      </defs>
      <rect x="1.2" y="1.2" width="29.6" height="29.6" rx="9" stroke="url(#mercant-gold)" stroke-width="1.6" />
      <path
        d="M8 23V9.6l8 9 8-9V23"
        stroke="url(#mercant-gold)"
        stroke-width="2.4"
        stroke-linecap="round"
        stroke-linejoin="round"
        fill="none"
      />
    </svg>
  );
};
