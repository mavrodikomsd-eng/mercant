import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, EmptyState, Sheet } from '../components';
import {
  getChannelInfo,
  getGiveaways,
  getMyStarsDiscount,
  joinGiveaway,
  redeemPromo,
  type ActiveStarsDiscount,
  type ChannelInfo,
  type GiveawayPublic,
} from '../lib/api';
import { fmt, timeLeft } from '../lib/format';
import { toast } from '../stores/toast';
import { useWallet } from '../stores/wallet';
import { IconCheck, IconClock, IconGem, IconInfo, IconSparkle, IconTag } from '../lib/icons';

function prizeLabel(g: GiveawayPublic): string {
  if (g.prize_type === 'cr') return `${fmt(g.prize_cr)} CR`;
  if (g.prize_type === 'item') return g.prize_item_name ? `Предмет «${g.prize_item_name}»` : 'Редкий предмет';
  return 'Premium на 30 дней';
}

export default function Events() {
  const wallet = useWallet();
  const [code, setCode] = createSignal('');
  const [redeeming, setRedeeming] = createSignal(false);
  const [discount, setDiscount] = createSignal<ActiveStarsDiscount | null>(null);
  const [channel, setChannel] = createSignal<ChannelInfo | null>(null);
  const [giveaways, setGiveaways] = createSignal<GiveawayPublic[] | null>(null);
  const [joiningId, setJoiningId] = createSignal<string | null>(null);
  const [subSheetOpen, setSubSheetOpen] = createSignal(false);

  const loadAll = () => {
    getChannelInfo().then(setChannel).catch(() => {});
    getMyStarsDiscount().then(setDiscount).catch(() => {});
    getGiveaways().then(setGiveaways).catch(() => setGiveaways([]));
  };

  onMount(loadAll);

  const activateCode = async () => {
    const c = code().trim();
    if (!c || redeeming()) return;
    setRedeeming(true);
    try {
      const res = await redeemPromo(c);
      toast(res.message, 'ok');
      setCode('');
      wallet.refresh();
      getMyStarsDiscount().then(setDiscount).catch(() => {});
    } catch (e) {
      const msg = e instanceof Error ? e.message : 'Не удалось активировать промокод';
      toast(msg, 'err');
      if (msg.toLowerCase().includes('подписк')) setSubSheetOpen(true);
    }
    setRedeeming(false);
  };

  const join = async (g: GiveawayPublic) => {
    if (joiningId()) return;
    setJoiningId(g.id);
    try {
      const res = await joinGiveaway(g.id);
      toast(res.already ? 'Ты уже участвуешь в этом розыгрыше' : 'Заявка на участие принята!', 'ok');
      getGiveaways().then(setGiveaways).catch(() => {});
    } catch (e) {
      const msg = e instanceof Error ? e.message : 'Не удалось принять участие';
      toast(msg, 'err');
      if (msg.toLowerCase().includes('подписк')) setSubSheetOpen(true);
    }
    setJoiningId(null);
  };

  return (
    <div class="page">
      {/* Ввод промокода */}
      <Card hero class="pop">
        <div class="flex between g8 mb8">
          <div class="flex g8">
            <span class="ico" style={{ color: 'var(--gold)' }}><IconTag size={17} /></span>
            <span style={{ 'font-weight': 700, 'font-size': '14.5px' }}>Промокод из канала</span>
          </div>
          <Show when={channel()?.channel_link}>
            <a
              href={channel()!.channel_link}
              target="_blank"
              rel="noreferrer"
              class="chip-tag"
              style={{ '--rc': 'var(--gold)', 'text-decoration': 'none' }}
            >
              Канал
            </a>
          </Show>
        </div>
        <div class="small dim mb10" style={{ 'line-height': 1.45 }}>
          Вводи промокоды из Telegram-канала MERCANT: начисляем CR или скидку на донат звёздами.
        </div>
        <div class="flex g8">
          <input
            class="input grow"
            placeholder="Например: MERCANT500"
            value={code()}
            onInput={(e) => setCode(e.currentTarget.value.toUpperCase())}
            onKeyDown={(e) => e.key === 'Enter' && activateCode()}
          />
          <Button variant="primary" disabled={redeeming() || !code().trim()} onClick={activateCode}>
            {redeeming() ? '…' : 'Активировать'}
          </Button>
        </div>
        <Show when={discount() && discount()!.discount_pct > 0}>
          <div class="event-bonus mt12">
            <IconGem size={14} /> Активна скидка -{discount()!.discount_pct}% на звёзды ({discount()!.code}) — применится в /topup и /premium
          </div>
        </Show>
      </Card>

      {/* Розыгрыши */}
      <div class="sec mt16">
        <h2>Розыгрыши</h2>
        <span class="small dim">{giveaways() ? giveaways()!.filter((g) => g.status === 'active').length : '…'} активн.</span>
      </div>

      <Show
        when={giveaways() !== null}
        fallback={<div class="sk" style={{ height: '140px', 'border-radius': '18px' }} />}
      >
        <Show
          when={giveaways()!.length > 0}
          fallback={
            <EmptyState
              icon={<IconSparkle size={26} />}
              title="Розыгрышей пока нет"
              note="Следи за нашим Telegram-каналом — новые розыгрыши и промокоды появляются там."
            />
          }
        >
          <div style={{ display: 'grid', gap: '10px' }}>
            <For each={giveaways()!}>
              {(g) => {
                const isActive = () => g.status === 'active';
                return (
                  <div class="event-card" classList={{ live: isActive() }}>
                    <div class="flex between g8 mb8">
                      <span
                        class="chip-tag"
                        style={{ '--rc': isActive() ? 'var(--gold)' : g.is_winner ? 'var(--green)' : 'var(--tx-3)' }}
                      >
                        {isActive() ? 'Идёт сейчас' : g.is_winner ? 'Вы победили!' : 'Завершён'}
                      </span>
                      <Show when={isActive()} fallback={<span class="small dim">{g.participants_count} участн.</span>}>
                        <span class="small dim flex g6">
                          <IconClock size={12} /> {timeLeft(g.ends_at)} · {g.participants_count} участн.
                        </span>
                      </Show>
                    </div>

                    <div style={{ 'font-weight': 700, 'font-size': '15px' }}>{g.title}</div>
                    <Show when={g.description}>
                      <div class="small muted mt6" style={{ 'line-height': 1.5 }}>{g.description}</div>
                    </Show>

                    <div class="event-bonus mt12">
                      <IconSparkle size={13} /> Приз: {prizeLabel(g)} · Победителей: {g.winners_count}
                    </div>

                    <Show when={isActive()}>
                      <Show
                        when={!g.joined}
                        fallback={
                          <div class="small mt12 flex g6" style={{ color: 'var(--green)', 'font-weight': 600 }}>
                            <IconCheck size={14} /> Ты участвуешь — жди итогов!
                          </div>
                        }
                      >
                        <Button
                          variant="primary"
                          block
                          class="mt12"
                          disabled={joiningId() === g.id}
                          onClick={() => join(g)}
                        >
                          {joiningId() === g.id ? 'Проверяем…' : 'Участвовать'}
                        </Button>
                      </Show>
                    </Show>

                    <Show when={!isActive() && g.winners.length > 0}>
                      <div class="small dim mt10" style={{ 'line-height': 1.45 }}>
                        Победители: <span style={{ color: 'var(--tx-1)', 'font-weight': 600 }}>{g.winners.join(', ')}</span>
                      </div>
                    </Show>
                  </div>
                );
              }}
            </For>
          </div>
        </Show>
      </Show>

      <Show when={channel()?.channel_id}>
        <div class="card card-tight flex g10 mt12">
          <span class="ico"><IconInfo size={17} /></span>
          <div class="small dim" style={{ 'line-height': 1.45 }}>
            Для большинства промокодов и розыгрышей нужна подписка на канал {channel()!.channel_id}.
          </div>
        </div>
      </Show>

      <Sheet open={subSheetOpen()} title="Требуется подписка на канал" onClose={() => setSubSheetOpen(false)}>
        <div class="small muted mb12" style={{ 'line-height': 1.5 }}>
          Чтобы активировать промокод или участвовать в розыгрыше, подпишись на официальный Telegram-канал MERCANT.
        </div>
        <Show when={channel()?.channel_link}>
          <a
            href={channel()!.channel_link}
            target="_blank"
            rel="noreferrer"
            style={{ 'text-decoration': 'none', display: 'block' }}
          >
            <Button variant="primary" block>Открыть канал {channel()!.channel_id}</Button>
          </a>
        </Show>
      </Sheet>
    </div>
  );
}
