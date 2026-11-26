import { createSignal } from 'solid-js';
import { getWalletSummary } from '../lib/api';
import { useUserStore } from './user';

const [balance, setBalance] = createSignal(0);
const [delta7d, setDelta7d] = createSignal(0);
const [ready, setReady] = createSignal(false);

export function useWallet() {
  const refresh = async (): Promise<void> => {
    try {
      const summary = await getWalletSummary(useUserStore().user().id);
      setBalance(summary.cr);
      setDelta7d(summary.delta_7d);
      setReady(true);
    } catch {
      // ошибку показывают экраны при своих запросах; топбар просто ждёт
    }
  };

  return { balance, delta7d, ready, refresh, set: setBalance };
}
