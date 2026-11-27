import { createSignal, For, onMount, Show } from 'solid-js';
import { Button, Card, CountUp, ErrorState, Section } from '../components';
import { getTechInfo, type TechInfoResponse } from '../lib/api';
import { fmt } from '../lib/format';
import { IconLogoMark, IconSparkle } from '../lib/icons';
import { go } from '../lib/nav';

const STACK = [
  {
    name: 'Rust · Axum · SQLx',
    role: 'Бэкенд и экономика',
    note: 'Все балансы, кейсы, аукционы и контракты считаются на сервере в атомарных транзакциях с FOR UPDATE.',
    color: '#DEA584',
  },
  {
    name: 'SolidJS · TypeScript · Vite',
    role: 'Фронтенд Mini App',
    note: 'Реактивный UI без виртуального DOM, кастомная SVG-графика (76 предметов) и аркадные игры на Canvas.',
    color: '#3178C6',
  },
  {
    name: 'PostgreSQL 16',
    role: 'База данных',
    note: 'Целочисленный учёт валюты CR без плавающей точки, строгие внешние ключи и полный журнал операций.',
    color: '#62A8FF',
  },
  {
    name: 'Teloxide · Caddy HTTPS',
    role: 'Telegram-бот и прокси',
    note: 'Telegram Stars, Inline-карточки в чатах, авто-публикации в канал и раздача статики по HTTP/2.',
    color: '#43D99B',
  },
];

const FACTS = [
  {
    title: '0.00% доверия клиенту в деньгах',
    body: 'Подпись Telegram InitData проверяется по HMAC-SHA256 на каждом запросе. Подменить баланс или счёт в мини-игре через браузер нельзя.',
  },
  {
    title: 'Живой рынок 24/7',
    body: 'Фоновый воркер в Rust каждые 15 минут обновляет лоты NPC-торговцев, каждые 20 секунд закрывает истёкшие аукционы и раз в час начисляет доход предприятий.',
  },
  {
    title: 'Умный скупщик и защита от дюпа',
    body: 'Спрос скупщика меняется каждый день детерминированно, а все переводы, обмены и синтез проходят через блокировки строк в PostgreSQL.',
  },
];

export default function About() {
  const [data, setData] = createSignal<TechInfoResponse | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [barReady, setBarReady] = createSignal(false);
  const [openFact, setOpenFact] = createSignal<number>(0);

  const load = () => {
    setError(null);
    getTechInfo()
      .then((res) => {
        setData(res);
        requestAnimationFrame(() => requestAnimationFrame(() => setBarReady(true)));
      })
      .catch((e) => setError(e instanceof Error ? e.message : 'Не удалось загрузить данные'));
  };

  onMount(load);

  const kb = (bytes: number) => `${(bytes / 1024).toFixed(1)} КБ`;

  return (
    <div class="page">
      <Card hero class="pop mb12 case-hero case-hero-bunker_safe">
        <div class="flex g12">
          <IconLogoMark size={48} />
          <div class="grow" style={{ 'min-width': 0 }}>
            <div class="flex g8">
              <span style={{ 'font-weight': 800, 'font-size': '17px' }}>MERCANT</span>
              <span class="tech-pill">v2.0</span>
            </div>
            <div class="small dim">Архитектура, языки кода и живая телеметрия сервера</div>
          </div>
        </div>
      </Card>

      <Show when={error() === null} fallback={<ErrorState message={error()!} onRetry={load} />}>
        <Show when={data()} fallback={<div class="sk" style={{ height: '280px', 'border-radius': '16px' }} />}>
          {(d) => (
            <>
              {/* Языки кода (как на GitHub, с плавной анимацией полосы) */}
              <Section title="Языки проекта (live с сервера)">
                <Card hero class="pop d1">
                  <div class="flex between mb8">
                    <span class="small dim">Всего исходников</span>
                    <span class="num small" style={{ color: 'var(--gold-2)', 'font-weight': 700 }}>
                      {kb(d().total_code_bytes)}
                    </span>
                  </div>
                  <div class="lang-bar mb12">
                    <For each={d().languages}>
                      {(l) => (
                        <div
                          class="lang-seg"
                          style={{
                            width: barReady() ? `${Math.max(l.pct, 1.5)}%` : '0%',
                            background: l.color,
                          }}
                        />
                      )}
                    </For>
                  </div>
                  <div style={{ display: 'grid', gap: '8px' }}>
                    <For each={d().languages}>
                      {(l) => (
                        <div class="flex between g8">
                          <div class="flex g8">
                            <span class="lang-dot" style={{ background: l.color, color: l.color }} />
                            <span style={{ 'font-weight': 650, 'font-size': '13px' }}>{l.name}</span>
                          </div>
                          <div class="flex g10">
                            <span class="small dim">{kb(l.bytes)}</span>
                            <span class="num small" style={{ 'font-weight': 700, width: '48px', 'text-align': 'right' }}>
                              {l.pct.toFixed(1)}%
                            </span>
                          </div>
                        </div>
                      )}
                    </For>
                  </div>
                </Card>
              </Section>

              {/* Живая статистика */}
              <Section title="Живая телеметрия">
                <div class="tech-grid pop d2">
                  <div class="tech-kpi">
                    <div class="flex g6 small dim mb4">
                      <span class="pulse-dot" />
                      <span>Онлайн (5 мин)</span>
                    </div>
                    <div class="num" style={{ 'font-size': '20px', 'font-weight': 800, color: 'var(--green)' }}>
                      <CountUp value={d().stats.online_now} /> / <CountUp value={d().stats.players} />
                    </div>
                  </div>
                  <div class="tech-kpi">
                    <div class="small dim mb4">Предметов в обороте</div>
                    <div class="num" style={{ 'font-size': '20px', 'font-weight': 800, color: 'var(--gold-2)' }}>
                      <CountUp value={d().stats.items_in_circulation} />
                    </div>
                  </div>
                  <div class="tech-kpi">
                    <div class="small dim mb4">Транзакций в БД</div>
                    <div class="num" style={{ 'font-size': '20px', 'font-weight': 800, color: 'var(--blue)' }}>
                      <CountUp value={d().stats.transactions_total} />
                    </div>
                  </div>
                  <div class="tech-kpi">
                    <div class="small dim mb4">Видов / Миграций</div>
                    <div class="num" style={{ 'font-size': '20px', 'font-weight': 800, color: 'var(--purple)' }}>
                      {d().stats.catalog_items} / {d().stats.migrations_applied}
                    </div>
                  </div>
                </div>
                <div class="small dim center mt8">
                  Аптайм сервера: <b style={{ color: 'var(--tx)' }}>{fmt(Math.round(d().stats.uptime_hours))} ч</b>
                </div>
              </Section>
            </>
          )}
        </Show>
      </Show>

      {/* Стек технологий */}
      <Section title="Технологический стек">
        <div style={{ display: 'grid', gap: '8px' }} class="pop d3">
          <For each={STACK}>
            {(s) => (
              <div class="tech-stack-row">
                <span class="lang-dot" style={{ background: s.color, color: s.color, width: '12px', height: '12px' }} />
                <div class="grow" style={{ 'min-width': 0 }}>
                  <div class="flex between g8">
                    <span style={{ 'font-weight': 750, 'font-size': '13.5px' }}>{s.name}</span>
                    <span class="small dim">{s.role}</span>
                  </div>
                  <div class="small muted mt4" style={{ 'line-height': 1.4 }}>{s.note}</div>
                </div>
              </div>
            )}
          </For>
        </div>
      </Section>

      {/* Интересные факты */}
      <Section title="Как всё устроено">
        <div style={{ display: 'grid', gap: '8px' }} class="pop d4">
          <For each={FACTS}>
            {(f, idx) => (
              <div onClick={() => setOpenFact(openFact() === idx() ? -1 : idx())} style={{ cursor: 'pointer' }}>
                <Card tight>
                  <div class="flex between g8">
                    <div class="flex g8" style={{ 'min-width': 0 }}>
                      <span class="ico" style={{ color: 'var(--gold)' }}><IconSparkle size={16} /></span>
                      <span style={{ 'font-weight': 700, 'font-size': '13.5px' }}>{f.title}</span>
                    </div>
                    <span class="small dim">{openFact() === idx() ? '▲' : '▼'}</span>
                  </div>
                  <Show when={openFact() === idx()}>
                    <div class="small muted mt8" style={{ 'line-height': 1.45 }}>{f.body}</div>
                  </Show>
                </Card>
              </div>
            )}
          </For>
        </div>
      </Section>

      <div class="flex g8 mt16 pop d5">
        <Button
          variant="soft"
          class="grow"
          onClick={() => window.open(data()?.github_url ?? 'https://github.com/mavrodikomsd-eng', '_blank')}
        >
          GitHub автора
        </Button>
        <Button variant="primary" class="grow" onClick={() => go('/')}>
          На главную
        </Button>
      </div>
    </div>
  );
}
