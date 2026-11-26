import { useAuthStore, type User } from './auth';

const FALLBACK: User = {
  id: '',
  telegram_id: 0,
  username: null,
  first_name: null,
  language_code: null,
  is_bot: false,
  level: 1,
  xp: 0,
  xp_to_next: 1000,
  rep: 0,
  hours_in_game: 0,
  is_premium: false,
};

export function useUserStore() {
  const { user } = useAuthStore();
  return { user: () => user() ?? FALLBACK };
}
