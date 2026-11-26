import { Show } from 'solid-js';
import { Button, Card } from '../components';
import { IconBox, IconDice, IconFactory, IconLogoMark, IconStore } from '../lib/icons';
import { go } from '../lib/nav';

const GITHUB_URL = 'https://github.com/mavrodikomsd-eng';
// Ссылка на бота — вставить username бота, когда он будет выбран
const BOT_URL = '';

export default function About() {
  return (
    <div class="land">
      <button class="land-back" onClick={() => go('/')}>
        ← В игру
      </button>

      <div class="land-hero pop">
        <IconLogoMark size={68} />
        <div class="land-title gold-grad">MERCANT</div>
        <div class="land-tag">Коллекционная экономическая игра внутри Telegram</div>
      </div>

      <div class="land-feats pop d1">
        <div class="land-feat">
          <span class="ico"><IconBox size={18} /></span>
          <div>
            <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>Собирай коллекции</div>
            <div class="small dim">Предметы пяти редкостей — от обычных до легендарных</div>
          </div>
        </div>
        <div class="land-feat">
          <span class="ico"><IconStore size={18} /></span>
          <div>
            <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>Торгуй с игроками</div>
            <div class="small dim">Рынок, обмены и NPC-скупщик — валюта CR</div>
          </div>
        </div>
        <div class="land-feat">
          <span class="ico"><IconFactory size={18} /></span>
          <div>
            <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>Строй предприятия</div>
            <div class="small dim">Пассивный доход каждый игровой час</div>
          </div>
        </div>
        <div class="land-feat">
          <span class="ico"><IconDice size={18} /></span>
          <div>
            <div style={{ 'font-weight': 700, 'font-size': '13.5px' }}>Проверь удачу</div>
            <div class="small dim">Краш и кейсы — только на игровую валюту</div>
          </div>
        </div>
      </div>

      <Card class="card-tight pop d2">
        <div class="small muted" style={{ 'line-height': 1.5 }}>
          Мини-приложение Telegram: Rust-бэкенд, PostgreSQL, SolidJS-фронтенд.
          Экономика считается только на сервере — клиент не хранит баланс.
        </div>
      </Card>

      <div class="card card-tight pop d3 mt12">
        <div class="flex g12">
          <div class="avatar" style={{ width: '44px', height: '44px', 'font-size': '16px' }}>M</div>
          <div class="grow">
            <div style={{ 'font-weight': 700, 'font-size': '14px' }}>Создатель — mavrodikomsd</div>
            <div class="small dim">Идея, код и дизайн — в одном лице</div>
          </div>
        </div>
        <Button
          variant="soft"
          block
          class="mt12"
          onClick={() => window.open(GITHUB_URL, '_blank')}
        >
          GitHub автора
        </Button>
      </div>

      <div class="pop d4 mt16">
        <Show
          when={BOT_URL !== ''}
          fallback={
            <Button variant="primary" size="lg" block disabled>
              Бот скоро запустится
            </Button>
          }
        >
          <Button variant="primary" size="lg" block onClick={() => window.open(BOT_URL, '_blank')}>
            Играть в Telegram
          </Button>
        </Show>
      </div>

      <div class="small dim center pop d5" style={{ 'margin-top': '18px' }}>
        © 2026 MERCANT · mercant.fun
      </div>
    </div>
  );
}
