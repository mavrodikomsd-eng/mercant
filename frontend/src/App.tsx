import { createSignal, Match, onCleanup, onMount, Show, Switch } from 'solid-js';
import { setNavHandler, go } from './lib/nav';
import { useAuthStore } from './stores/auth';
import { presence } from './lib/api';
import { toast } from './stores/toast';
import { Button, EmptyState, TabBar, Toasts, TopBar } from './components';
import { IconBox, IconFactory, IconLogoMark, IconStore } from './lib/icons';

import About from './pages/About';
import Dashboard from './pages/Dashboard';
import Inventory from './pages/Inventory';
import Collections from './pages/Collections';
import Market from './pages/Market';
import NpcShop from './pages/NpcShop';
import NpcSell from './pages/NpcSell';
import Trades from './pages/Trades';
import Businesses from './pages/Businesses';
import Profile from './pages/Profile';
import Achievements from './pages/Achievements';
import Quests from './pages/Quests';
import Events from './pages/Events';
import Settings from './pages/Settings';
import Premium from './pages/Premium';
import Casino from './pages/Casino';
import Feedback from './pages/Feedback';
import Player from './pages/Player';
import Transactions from './pages/Transactions';
import Catalog from './pages/Catalog';
import Games from './pages/Games';
import Cases from './pages/Cases';
import Contracts from './pages/Contracts';
import Clans from './pages/Clans';
import Admin from './pages/Admin';

const TITLES: Record<string, { title: string; back?: boolean }> = {
  '/': { title: 'MERCANT' },
  '/inventory': { title: 'Инвентарь' },
  '/collections': { title: 'Коллекции' },
  '/market': { title: 'Рынок' },
  '/profile': { title: 'Профиль' },
  '/npc-shop': { title: 'NPC-магазин', back: true },
  '/npc-sell': { title: 'Скупщик', back: true },
  '/trades': { title: 'Обмены', back: true },
  '/businesses': { title: 'Предприятия', back: true },
  '/achievements': { title: 'Достижения', back: true },
  '/quests': { title: 'Задания', back: true },
  '/events': { title: 'События', back: true },
  '/settings': { title: 'Настройки', back: true },
  '/feedback': { title: 'Обратная связь', back: true },
  '/premium': { title: 'Premium', back: true },
  '/casino': { title: 'Казино', back: true },
  '/games': { title: 'Мини-игры', back: true },
  '/cases': { title: 'Кейсы', back: true },
  '/contracts': { title: 'Контракты', back: true },
  '/clans': { title: 'Кланы', back: true },
  '/catalog': { title: 'Каталог предметов', back: true },
  '/tech': { title: 'О проекте и стек', back: true },
  '/about': { title: 'О проекте и стек', back: true },
  '/transactions': { title: 'История операций', back: true },
  '/admin': { title: 'Админ-панель', back: true },
};

function Screen(props: { path: string }) {
  return (
    <Switch>
      <Match when={props.path === '/' || !TITLES[props.path]}>
        <Dashboard />
      </Match>
      <Match when={props.path === '/inventory'}><Inventory /></Match>
      <Match when={props.path === '/collections'}><Collections /></Match>
      <Match when={props.path === '/market'}><Market /></Match>
      <Match when={props.path === '/npc-shop'}><NpcShop /></Match>
      <Match when={props.path === '/npc-sell'}><NpcSell /></Match>
      <Match when={props.path === '/trades'}><Trades /></Match>
      <Match when={props.path === '/businesses'}><Businesses /></Match>
      <Match when={props.path === '/profile'}><Profile /></Match>
      <Match when={props.path === '/achievements'}><Achievements /></Match>
      <Match when={props.path === '/quests'}><Quests /></Match>
      <Match when={props.path === '/events'}><Events /></Match>
      <Match when={props.path === '/settings'}><Settings /></Match>
      <Match when={props.path === '/feedback'}><Feedback /></Match>
      <Match when={props.path?.startsWith('/player/')}><Player /></Match>
      <Match when={props.path === '/premium'}><Premium /></Match>
      <Match when={props.path === '/casino'}><Casino /></Match>
      <Match when={props.path === '/games'}><Games /></Match>
      <Match when={props.path === '/cases'}><Cases /></Match>
      <Match when={props.path === '/contracts'}><Contracts /></Match>
      <Match when={props.path === '/clans'}><Clans /></Match>
      <Match when={props.path === '/catalog'}><Catalog /></Match>
      <Match when={props.path === '/tech' || props.path === '/about'}><About /></Match>
      <Match when={props.path === '/transactions'}><Transactions /></Match>
      <Match when={props.path === '/admin'}><Admin /></Match>
    </Switch>
  );
}

export default function App() {
  const { isAuthenticated, user, login, setUser } = useAuthStore();
  const [path, setPath] = createSignal(window.location.pathname || '/');
  const [authing, setAuthing] = createSignal(false);

  // Пинг присутствия раз в минуту — сервер копит «время в игре»
  const startPresenceLoop = () => {
    const id = setInterval(() => {
      presence()
        .then((h) => {
          const u = user();
          if (u) setUser({ ...u, hours_in_game: h });
        })
        .catch(() => {});
    }, 60_000);
    onCleanup(() => clearInterval(id));
  };

  setNavHandler((p) => {
    if (p !== window.location.pathname) window.history.pushState({}, '', p);
    setPath(p);
  });

  onMount(() => {
    const onPop = () => setPath(window.location.pathname || '/');
    window.addEventListener('popstate', onPop);
    onCleanup(() => window.removeEventListener('popstate', onPop));

    const tg = window.Telegram?.WebApp;
    if (tg) {
      tg.ready();
      tg.expand();
      // Тёмная тема Telegram вокруг Mini App — совпадает с нашей
      tg.setHeaderColor?.('#0B1120');
      tg.setBackgroundColor?.('#0B1120');
    }

    const initData = tg?.initData;

    if (isAuthenticated()) {
      // Тихо обновляем сессию от сервера (подтягивает is_admin, уровень, premium и свежий профиль)
      if (initData) {
        login(initData).catch(() => {});
      }
      startPresenceLoop();
      return;
    }
    if (initData) {
      setAuthing(true);
      login(initData)
        .then(() => {
          go('/');
          startPresenceLoop();
        })
        .catch(() => toast('Не удалось войти через Telegram', 'err'))
        .finally(() => setAuthing(false));
    }
  });

  const signIn = async () => {
    setAuthing(true);
    try {
      const initData = window.Telegram?.WebApp?.initData;
      await login(initData ?? '');
      startPresenceLoop();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Ошибка авторизации', 'err');
    }
    setAuthing(false);
  };

  return (
    <>
      <div class="bg-glow" />
      <Show when={path() === '/about'} fallback={
        <Show when={isAuthenticated() && user()} fallback={<AuthScreen busy={authing()} onEnter={signIn} />}>
          <TopBar title={TITLES[path()]?.title ?? 'MERCANT'} back={TITLES[path()]?.back} />
          <Show when={path()} keyed>
            {(p) => (
              <div class="screen">
                <Screen path={p} />
              </div>
            )}
          </Show>
          <TabBar current={path()} />
        </Show>
      }>
        <About />
      </Show>
      <Toasts />
    </>
  );
}

function AuthScreen(props: { busy: boolean; onEnter: () => void }) {
  return (
    <div class="auth">
      <div class="auth-logo pop">
        <IconLogoMark size={72} />
      </div>
      <div class="auth-name pop d1 gold-grad">MERCANT</div>
      <div class="auth-tag pop d2">Коллекционируй. Торгуй. Строй империю.</div>
      <div class="auth-feats pop d3">
        <div class="auth-feat"><span class="ico"><IconBox size={17} /></span>Инвентарь с редкостями</div>
        <div class="auth-feat"><span class="ico"><IconStore size={17} /></span>Рынок игроков и NPC</div>
        <div class="auth-feat"><span class="ico"><IconFactory size={17} /></span>Предприятия и пассивный доход</div>
      </div>
      <div class="pop d4 w100">
        <Button variant="primary" size="lg" block disabled={props.busy} onClick={props.onEnter}>
          {props.busy ? 'Входим…' : 'Войти через Telegram'}
        </Button>
      </div>
      <button class="land-back pop d5" onClick={() => go('/about')}>
        О проекте · создатель
      </button>
      <div class="small dim pop d5 center" style={{ 'line-height': 1.5 }}>
        Mini App работает внутри Telegram
      </div>
    </div>
  );
}
