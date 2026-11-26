import { createSignal } from 'solid-js';
import { authenticate } from '../lib/api';

export interface User {
  id: string;
  telegram_id: number;
  username: string | null;
  first_name: string | null;
  language_code: string | null;
  is_bot: boolean;
  level: number;
  xp: number;
  xp_to_next: number;
  rep: number;
  hours_in_game: number;
  is_premium: boolean;
  is_admin?: boolean;
}

let userSignal: ReturnType<typeof createSignal<User | null>> | null = null;
let isAuthenticatedSignal: ReturnType<typeof createSignal<boolean>> | null = null;

/** Старые demo/mock-сессии писали в localStorage не-UUID id — такие записи выкидываем. */
const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function loadStoredUser(): User | null {
  try {
    const stored = localStorage.getItem('mercant_user');
    const parsed: unknown = stored ? JSON.parse(stored) : null;
    const u = parsed as User | null;
    const valid =
      !!u &&
      typeof u === 'object' &&
      UUID_RE.test(String(u.id ?? '')) &&
      Number(u.telegram_id ?? 0) > 0;
    if (valid) return u;
    localStorage.removeItem('mercant_user');
    localStorage.removeItem('mercant_token');
    return null;
  } catch {
    localStorage.removeItem('mercant_user');
    return null;
  }
}

export function useAuthStore() {
  if (!userSignal) {
    const initialUser = loadStoredUser();
    userSignal = createSignal<User | null>(initialUser);
    isAuthenticatedSignal = createSignal(!!initialUser);
  }
  const userSig = userSignal!;
  const authSig = isAuthenticatedSignal!;
  return {
    user: userSig[0],
    setUser: userSig[1],
    isAuthenticated: authSig[0],
    setIsAuthenticated: authSig[1],
    login: async (initData: string) => {
      const response = await authenticate(initData);
      const user: User = {
        id: response.internal_user_id,
        telegram_id: response.user_id,
        username: response.username,
        first_name: response.first_name,
        language_code: response.language_code,
        is_bot: response.is_bot,
        level: response.level ?? 1,
        xp: response.xp ?? 0,
        xp_to_next: response.xp_to_next ?? 1000,
        rep: response.rep ?? 0,
        hours_in_game: response.hours_in_game ?? 0,
        is_premium: response.is_premium ?? false,
        is_admin: response.is_admin ?? false,
      };
      localStorage.setItem('mercant_token', response.internal_user_id);
      localStorage.setItem('mercant_user', JSON.stringify(user));
      userSig[1](user);
      authSig[1](true);
      return user;
    },
    logout: () => {
      localStorage.removeItem('mercant_token');
      localStorage.removeItem('mercant_user');
      userSig[1](null);
      authSig[1](false);
    },
  };
}
