import { createSignal, For, Show } from 'solid-js';
import { Button, Card } from '../components';
import { createFeedback } from '../lib/api';
import { toast } from '../stores/toast';
import { IconAlert } from '../lib/icons';

const KINDS = [
  { kind: 'bug', label: 'Баг' },
  { kind: 'idea', label: 'Предложение' },
  { kind: 'complaint', label: 'Жалоба' },
  { kind: 'other', label: 'Другое' },
];

/** Обратная связь: баги, идеи, жалобы — за ценные отчёты владелец начисляет CR. */
export default function Feedback() {
  const [kind, setKind] = createSignal('bug');
  const [text, setText] = createSignal('');
  const [sent, setSent] = createSignal(false);
  const [busy, setBusy] = createSignal(false);

  const send = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await createFeedback(kind(), text().trim());
      setSent(true);
      toast('Отчёт отправлен — спасибо!', 'ok');
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Не удалось отправить', 'err');
    }
    setBusy(false);
  };

  return (
    <div class="page">
      <Card class="card-tight flex g10 mb12">
        <span class="ico" style={{ color: 'var(--gold)' }}><IconAlert size={17} /></span>
        <div class="small dim" style={{ 'line-height': 1.45 }}>
          Нашёл баг, хочешь что-то улучшить или пожаловаться? Напиши здесь — ценные отчёты награждаются CR (решает владелец игры).
        </div>
      </Card>

      <Card class="card-tight">
        <div class="chips no-sb mt8">
          <For each={KINDS}>
            {(k) => (
              <button class="chip" classList={{ on: kind() === k.kind }} onClick={() => setKind(k.kind)}>
                {k.label}
              </button>
            )}
          </For>
        </div>
        <textarea
          class="input input-area mt8"
          placeholder="Опиши подробнее: что сломалось, что улучшить, чего не хватает…"
          maxlength={2000}
          value={text()}
          onInput={(e) => setText(e.currentTarget.value)}
        />
        <div class="flex between mt8">
          <span class="small dim">Минимум 10 символов</span>
          <span class="small" classList={{ dim: text().trim().length < 10 }} style={{ color: text().trim().length >= 10 ? 'var(--green)' : undefined }}>
            {text().trim().length}/10
          </span>
        </div>
        <Show when={!sent()}>
          <Button
            variant="primary"
            block
            class="mt12"
            disabled={busy() || text().trim().length < 10}
            onClick={send}
          >
            {busy() ? 'Отправляем…' : text().trim().length < 10 ? 'Допиши ещё немного' : 'Отправить'}
          </Button>
        </Show>
        <Show when={sent()}>
          <div class="small center mt12" style={{ color: 'var(--green)' }}>
            Отчёт отправлен — если подтвердится, начислим CR
          </div>
          <Button variant="soft" block class="mt8" onClick={() => { setSent(false); setText(''); }}>
            Написать ещё
          </Button>
        </Show>
      </Card>
    </div>
  );
}
