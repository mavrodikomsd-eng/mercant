import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card } from '../components';
import {
  createSupportInvoice,
  getMyStarsDiscount,
  getPremiumStatus,
  type ActiveStarsDiscount,
  type PremiumStatus,
} from '../lib/api';
import { IconCheck, IconGem } from '../lib/icons';
import { toast } from '../stores/toast';

const PERKS = [
  'Корона рядом с ником в топе коллекционеров',
  'Комиссия рынка 3% вместо 5%',
  'Титул Premium в профиле',
  'Будущие плюшки — раньше остальных',
];

const BOT_USERNAME = 'mercanteebot';

const PLANS = [
  { code: 'month', name: 'Месячная', stars: 250, period: 'в месяц', featured: false, note: 'Все плюшки на 30 дней' },
  { code: 'year', name: 'Годовая', stars: 2490, period: 'в год', featured: true, note: 'Дешевле на 17% — два месяца в подарок' },
  { code: 'life', name: 'Навсегда', stars: 9990, period: 'разовый платёж', featured: false, note: 'Premium без ограничений по времени' },
];

const SUPPORT_AMOUNTS = [15, 50, 100, 250, 500];

function openTgUrl(url: string) {
  const wa = (window as unknown as { Telegram?: { WebApp?: { openTelegramLink?: (u: string) => void } } })
    .Telegram?.WebApp;
  if (wa?.openTelegramLink) {
    wa.openTelegramLink(url);
  } else {
    window.open(url, '_blank');
  }
}

function openBuy(code: string) {
  openTgUrl(`https://t.me/${BOT_USERNAME}?start=premium_${code}`);
}

/** Premium за звёзды Telegram: покупка через бота, активация сразу после оплаты. */
export default function Premium() {
  const [status, setStatus] = createSignal<PremiumStatus | null>(null);
  const [discount, setDiscount] = createSignal<ActiveStarsDiscount | null>(null);
  const [busySupport, setBusySupport] = createSignal<number | null>(null);

  const supportProject = async (stars: number) => {
    if (busySupport() !== null) return;
    setBusySupport(stars);
    try {
      const wa = (
        window as unknown as {
          Telegram?: {
            WebApp?: {
              openInvoice?: (url: string, cb?: (status: string) => void) => void;
            };
          };
        }
      ).Telegram?.WebApp;

      if (wa?.openInvoice) {
        const { invoice_link } = await createSupportInvoice(stars);
        if (invoice_link) {
          wa.openInvoice(invoice_link, (st) => {
            setBusySupport(null);
            if (st === 'paid') {
              toast(`Спасибо за поддержку проекта (${stars}⭐)! 💖`, 'ok');
            } else if (st === 'failed') {
              toast('Оплата не прошла. Попробуй позже.', 'err');
            }
          });
          return;
        }
      }
      openTgUrl(`https://t.me/${BOT_USERNAME}?start=support_${stars}`);
    } catch {
      openTgUrl(`https://t.me/${BOT_USERNAME}?start=support_${stars}`);
    } finally {
      setBusySupport(null);
    }
  };

  onMount(() => {
    getPremiumStatus().then(setStatus).catch(() => setStatus(null));
    getMyStarsDiscount().then(setDiscount).catch(() => {});
  });

  const untilLabel = () => {
    const s = status()?.until;
    if (!s) return '';
    const d = new Date(s);
    return Number.isNaN(d.getTime())
      ? ''
      : d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' });
  };

  return (
    <div class="page">
      <Card hero class="pop center">
        <div style={{ display: 'grid', 'place-items': 'center', color: 'var(--gold)', 'margin-bottom': '10px' }}>
          <IconGem size={40} />
        </div>
        <div class="h-page gold-grad">Premium</div>
        <div class="small muted mt8" style={{ 'max-width': '280px', margin: '8px auto 0', 'line-height': 1.5 }}>
          Статус для тех, кто поддерживает игру. Без pay-to-win: шансы предметов и экономика не меняются.
        </div>
      </Card>

      <Show
        when={status()?.active === true}
        fallback={
          <Card class="card-tight flex g10 mb12">
            <span class="ico" style={{ color: 'var(--gold)' }}><IconGem size={18} /></span>
            <div class="small muted" style={{ 'line-height': 1.45 }}>
              Оплата звёздами Telegram — счёт пришлёт бот, активация сразу после оплаты.
            </div>
          </Card>
        }
      >
        <Card hero class="card-tight flex g10 mt12">
          <span class="ico" style={{ color: 'var(--gold)' }}><IconGem size={18} /></span>
          <div class="grow" style={{ 'min-width': 0 }}>
            <div style={{ 'font-weight': 700, 'font-size': '14px' }}>
              Premium активен
              <Show when={status()?.lifetime}> — навсегда</Show>
            </div>
            <div class="small dim">
              <Show when={status()?.lifetime} fallback={`Действует до ${untilLabel()}`}>
                Спасибо за поддержку игры!
              </Show>
            </div>
          </div>
        </Card>
      </Show>

      <Show when={discount() && discount()!.discount_pct > 0}>
        <Card hero class="card-tight flex g10 mb12">
          <span class="ico" style={{ color: 'var(--gold)' }}><IconGem size={18} /></span>
          <div class="small" style={{ 'line-height': 1.45 }}>
            Активна скидка <b style={{ color: 'var(--gold-2)' }}>-{discount()!.discount_pct}%</b> по промокоду <b>{discount()!.code}</b> — счёт в боте придёт уже со скидкой!
          </div>
        </Card>
      </Show>

      <div class="sec">
        <h2>Что входит</h2>
      </div>
      <Card class="card-tight">
        <For each={PERKS}>
          {(p) => (
            <div class="row">
              <span class="ico" style={{ color: 'var(--green)' }}>
                <IconCheck size={15} />
              </span>
              <span class="grow" style={{ 'font-size': '13px', 'font-weight': 600 }}>{p}</span>
            </div>
          )}
        </For>
      </Card>

      <div class="sec">
        <h2>Варианты</h2>
      </div>
      <div style={{ display: 'grid', gap: '10px' }}>
        <For each={PLANS}>
          {(p) => (
            <Card tight class={p.featured ? 'pop r-legendary' : 'pop'}>
              <div class="flex between g8">
                <div class="grow" style={{ 'text-align': 'left', 'min-width': 0 }}>
                  <div class="flex g8">
                    <span style={{ 'font-weight': 700, 'font-size': '14px' }}>{p.name}</span>
                    <Show when={p.featured}>
                      <span class="chip-tag" style={{ '--rc': 'var(--gold)' }}>выгодно</span>
                    </Show>
                  </div>
                  <div class="small dim">{p.note}</div>
                </div>
                <div class="end" style={{ flex: 'none' }}>
                  <div class="num" style={{ 'font-size': '16px', color: 'var(--gold-2)', 'font-weight': 700 }}>
                    {p.stars}⭐
                  </div>
                  <div class="small dim">{p.period}</div>
                </div>
              </div>
              <Button variant={p.featured ? 'primary' : 'soft'} block class="mt12" onClick={() => openBuy(p.code)}>
                Купить через Telegram
              </Button>
            </Card>
          )}
        </For>
      </div>

      <div class="sec">
        <h2>Поддержать проект</h2>
      </div>
      <Card tight class="pop">
        <div class="small muted mb12" style={{ 'line-height': 1.45 }}>
          Добровольный донат звёздами Telegram — помогает оплачивать сервер и развивать игру без рекламы и pay-to-win.
        </div>
        <div class="flex g8" style={{ 'flex-wrap': 'wrap' }}>
          <For each={SUPPORT_AMOUNTS}>
            {(s) => (
              <Button
                variant={s === 100 ? 'primary' : 'soft'}
                size="sm"
                loading={busySupport() === s}
                disabled={busySupport() !== null}
                onClick={() => supportProject(s)}
              >
                {s}⭐
              </Button>
            )}
          </For>
        </div>
      </Card>

      <div class="small dim center mt16" style={{ 'line-height': 1.5 }}>
        Оплата через Telegram Stars. Premium и поддержка не влияют на шансы предметов и не дают игровых преимуществ.
      </div>
    </div>
  );
}
