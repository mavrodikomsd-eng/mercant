import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, ErrorState, LoadingSpinner } from '../components';
import { getNotificationSettings, updateNotificationSettings, type NotificationSettings } from '../lib/api';
import { useUserStore } from '../stores/user';
import { toast } from '../stores/toast';
import { IconAlert, IconBell } from '../lib/icons';

const ROWS: { key: keyof NotificationSettings & `notifications_${string}`; label: string; note: string }[] = [
  { key: 'notifications_trades', label: 'Сделки', note: 'Новые сделки и продажи лотов' },
  { key: 'notifications_exchanges', label: 'Обмены', note: 'Предложения и ответы по обменам' },
  { key: 'notifications_purchases', label: 'Покупки', note: 'Ваши покупки и подтверждения' },
  { key: 'notifications_system', label: 'Системные', note: 'Важные системные уведомления' },
  { key: 'notifications_events', label: 'События', note: 'Старт и финал игровых событий' },
  { key: 'notifications_feedback', label: 'Обратная связь', note: 'Ответы на обращения в поддержку' },
];

export default function Settings() {
  const [settings, setSettings] = createSignal<NotificationSettings | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const { user } = useUserStore();

  const load = () => {
    setError(null);
    setSettings(null);
    getNotificationSettings(user().id)
      .then(setSettings)
      .catch((e) => setError(e instanceof Error ? e.message : 'Неизвестная ошибка'));
  };

  onMount(load);

  const toggle = async (key: string, value: boolean) => {
    try {
      const updated = await updateNotificationSettings({ user_id: user().id, [key]: value });
      setSettings(updated);
      toast('Настройки сохранены');
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось сохранить', 'err');
    }
  };

  return (
    <div class="page">
      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={settings()} fallback={<LoadingSpinner center />}>
          <div class="sec">
            <h2>Уведомления</h2>
          </div>
          <Card class="card-tight">
            <For each={ROWS}>
              {(r) => (
                <div class="row">
                  <div class="grow" style={{ 'min-width': 0 }}>
                    <div style={{ 'font-weight': 650, 'font-size': '13.5px' }}>{r.label}</div>
                    <div class="small dim">{r.note}</div>
                  </div>
                  <div
                    class="switch"
                    classList={{ on: Boolean(settings()![r.key]) }}
                    role="switch"
                    aria-checked={Boolean(settings()![r.key])}
                    aria-label={r.label}
                    onClick={() => toggle(r.key, !settings()![r.key])}
                  />
                </div>
              )}
            </For>
          </Card>

          <div class="card card-tight flex g10 mt12">
            <span class="ico"><IconBell size={17} /></span>
            <div class="small dim" style={{ 'line-height': 1.45 }}>
              Уведомления дублируются ботом в личные сообщения, если это включено в настройках Telegram.
            </div>
          </div>

          <div class="card card-tight flex g10 mt12">
            <span class="ico"><IconAlert size={17} /></span>
            <div class="small dim" style={{ 'line-height': 1.45 }}>
              Баги, идеи и жалобы — на отдельном экране «Обратная связь» (из меню профиля).
            </div>
          </div>
        </Show>
      </Show>
    </div>
  );
}
