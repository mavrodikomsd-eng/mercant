/// Демо-данные MERCANT для работы фронтенда без бэкенда (VITE_MOCK=1).
/// Полностью повторяет сигнатуры реального API; мутации меняют состояние
/// в памяти — покупки, продажи и награды в демо-режиме «настоящие».
import type {
  AchievementWithProgress,
  Balance,
  Business,
  CollectionItemDetail,
  CollectionReward,
  CollectionWithProgress,
  CreateBusinessRequest,
  InitDataResponse,
  InventoryItem,
  LeaderboardEntryResponse,
  MarketplaceListing,
  MarketplacePurchaseResult,
  NpcPurchaseResult,
  NpcSaleResult,
  Notification,
  NotificationSettings,
  Quest,
  QuestReward,
  Trade,
} from './api';

export const DEMO_USER_ID = 'demo-user-0001';

/** Демо-дельта баланса за 7 дней (для карточки на главной). */
export const DEMO_DELTA_7D = 1240;

const now = Date.now();
const isoAgo = (ms: number) => new Date(now - ms).toISOString();
const isoIn = (ms: number) => new Date(now + ms).toISOString();
const MIN = 60_000;
const HOUR = 3_600_000;
const DAY = 86_400_000;

const wait = (ms = 240) => new Promise<void>((r) => setTimeout(r, ms + Math.random() * 160));

// ---------- Каталог ----------

interface CatalogEntry {
  id: string;
  name: string;
  desc: string;
  rarity: string;
  price: number;
  collection: string | null;
  origin: string;
}

const CATALOG: CatalogEntry[] = [
  { id: 'i-chronograph', name: 'Хронограф «Меридиан»', desc: 'Швейцарский механизм 1968 года, латунный корпус.', rarity: 'legendary', price: 18500, collection: 'c-tech', origin: 'npc_shop' },
  { id: 'i-typewriter', name: 'Машинка «Ундервуд-5»', desc: 'Пишущая машинка с русской раскладкой, 1930-е.', rarity: 'rare', price: 6400, collection: 'c-tech', origin: 'market' },
  { id: 'i-radio', name: 'Приёмник «Рекорд-68»', desc: 'Ламповый радиоприёмник, дерево и латунь.', rarity: 'uncommon', price: 3100, collection: 'c-tech', origin: 'npc_shop' },
  { id: 'i-binocular', name: 'Бинокль «БПЦ-7»', desc: 'Полевой бинокль с заводским паспортом.', rarity: 'common', price: 1100, collection: 'c-tech', origin: 'npc_shop' },
  { id: 'i-player', name: 'Плеер «Электроника»', desc: 'Транзисторный плеер, рабочее состояние.', rarity: 'common', price: 900, collection: 'c-tech', origin: 'npc_shop' },
  { id: 'i-volga', name: 'Модель «Волга ГАЗ-21»', desc: 'Коллекционная модель 1:18, заводская окраска.', rarity: 'rare', price: 5800, collection: 'c-cars', origin: 'market' },
  { id: 'i-pobeda', name: 'Модель «Победа»', desc: 'Модель в масштабе 1:24, витринное состояние.', rarity: 'uncommon', price: 3900, collection: 'c-cars', origin: 'npc_shop' },
  { id: 'i-arctica', name: 'Карта «Арктика»', desc: 'Коллекционная карточка, серия «Экспедиции».', rarity: 'epic', price: 9700, collection: 'c-cards', origin: 'market' },
  { id: 'i-comet', name: 'Карта «Комета Галлея»', desc: 'Карточка из лимитированной серии, номер 118/500.', rarity: 'legendary', price: 15200, collection: 'c-cards', origin: 'market' },
  { id: 'i-aurora', name: 'Карта «Северное сияние»', desc: 'Карточка с голографическим слоем.', rarity: 'rare', price: 5200, collection: 'c-cards', origin: 'market' },
  { id: 'i-chervonets', name: 'Червонец 1976 года', desc: 'Золотая монета в защитной капсуле.', rarity: 'epic', price: 11300, collection: 'c-relics', origin: 'market' },
  { id: 'i-pearl', name: 'Колье «Аврора»', desc: 'Жемчужное колье, бархатный футляр.', rarity: 'legendary', price: 21000, collection: 'c-relics', origin: 'market' },
  { id: 'i-compass', name: 'Компас «Вега»', desc: 'Геологический компас с латунной стрелкой.', rarity: 'rare', price: 4700, collection: 'c-relics', origin: 'npc_shop' },
  { id: 'i-meteorite', name: 'Осколок метеорита', desc: 'Сертифицированный фрагмент, 42 грамма.', rarity: 'epic', price: 12600, collection: 'c-relics', origin: 'market' },
  { id: 'i-poster', name: 'Плакат «Космос-75»', desc: 'Рекламный плакат эпохи, лёгкие заломы.', rarity: 'uncommon', price: 2600, collection: 'c-relics', origin: 'npc_shop' },
  { id: 'i-briefcase', name: 'Портфель «Дипломат»', desc: 'Кожаный портфель с латунными замками.', rarity: 'common', price: 1400, collection: null, origin: 'npc_shop' },
];

const byId = (id: string) => CATALOG.find((c) => c.id === id)!;

// ---------- Инвентарь ----------

function inst(
  id: string,
  itemId: string,
  condition: string,
  acquiredFrom: string,
  pricePaid: number | null,
  msAgo: number,
  isListed = false,
  listingId: string | null = null,
): InventoryItem {
  const it = byId(itemId);
  return {
    id,
    item_id: it.id,
    owner_id: DEMO_USER_ID,
    condition,
    acquired_at: isoAgo(msAgo),
    acquired_from: acquiredFrom,
    price_paid: pricePaid,
    is_listed: isListed,
    listing_id: listingId,
    created_at: isoAgo(msAgo),
    updated_at: isoAgo(msAgo),
    item_name: it.name,
    item_description: it.desc,
    item_rarity: it.rarity,
    item_base_price: it.price,
    item_image_url: null,
    item_collection_id: it.collection,
    item_origin: it.origin,
    item_attributes: {},
    item_is_tradable: true,
    item_is_sellable_to_npc: true,
    item_is_active: true,
    item_created_at: isoAgo(msAgo),
    item_updated_at: isoAgo(msAgo),
  };
}

const state = {
  balance: 24680,
  delta7d: 1240,
  crashRounds: {} as Record<string, { bet: number; crashAt: number }>,
  inventory: [
    inst('v1', 'i-chronograph', 'new', 'NPC-магазин', 18500, 6 * DAY),
    inst('v2', 'i-comet', 'fine', 'Рынок · kira_t', 14900, 3 * DAY),
    inst('v3', 'i-chervonets', 'fine', 'Рынок · old_collector', 10900, 9 * DAY),
    inst('v4', 'i-arctica', 'worn', 'Обмен · nick_andrey', null, 12 * DAY),
    inst('v5', 'i-volga', 'fine', 'Рынок · mavr_77', 5600, 16 * DAY),
    inst('v6', 'i-typewriter', 'worn', 'NPC-магазин', 6400, 21 * DAY),
    inst('v7', 'i-compass', 'new', 'NPC-магазин', 4700, 2 * DAY),
    inst('v8', 'i-aurora', 'fine', 'Рынок · kira_t', 5600, 4 * DAY, true, 'l-4'),
    inst('v9', 'i-player', 'new', 'NPC-магазин', 900, 30 * DAY),
    inst('v10', 'i-briefcase', 'fine', 'Рынок · vova_t', 1500, 40 * DAY),
    inst('v11', 'i-radio', 'fine', 'NPC-магазин', 3100, 25 * DAY),
  ] as InventoryItem[],
  collections: [
    { id: 'c-tech', collected: 4, total: 5, claimed: false },
    { id: 'c-cars', collected: 2, total: 5, claimed: false },
    { id: 'c-cards', collected: 4, total: 5, claimed: false },
    { id: 'c-relics', collected: 5, total: 5, claimed: false },
  ],
  quests: [
    { id: 'q1', progress: 3, claimed: false },
    { id: 'q2', progress: 0, claimed: false },
    { id: 'q3', progress: 3, claimed: false },
    { id: 'q4', progress: 1, claimed: false },
  ],
  businesses: [
    { acc: 1260 },
    { acc: 0 },
    { acc: 540 },
  ],
  trades: [
    { id: 't1', status: 'pending' },
    { id: 't2', status: 'pending' },
    { id: 't3', status: 'completed' },
  ],
  npcStock: {
    'i-player': 12,
    'i-briefcase': 8,
    'i-radio': 5,
    'i-pobeda': 4,
    'i-binocular': 10,
    'i-poster': 6,
    'i-compass': 3,
  } as Record<string, number>,
};

const USER_NAME = 'maxim_m';

// ---------- Коллекции ----------

function collection(id: string): CollectionWithProgress {
  const meta: Record<string, { name: string; desc: string; cr: number; xp: number; permanent: boolean }> = {
    'c-tech': { name: 'Золотой век техники', desc: 'Плееры, приёмники и машинки ушедшей эпохи.', cr: 5000, xp: 500, permanent: true },
    'c-cars': { name: 'Классический транспорт', desc: 'Легенды дорог в масштабе 1:18 и 1:24.', cr: 4500, xp: 450, permanent: true },
    'c-cards': { name: 'Карточные войны', desc: 'Коллекционные карточки «Экспедиции».', cr: 8000, xp: 800, permanent: true },
    'c-relics': { name: 'Сокровища и реликвии', desc: 'Монеты, реликвии и следы истории.', cr: 12000, xp: 1200, permanent: true },
  };
  const row = state.collections.find((c) => c.id === id)!;
  const m = meta[id];
  return {
    id,
    name: m.name,
    description: m.desc,
    image_url: null,
    reward_cr: m.cr,
    reward_xp: m.xp,
    reward_item_id: null,
    reward_special: id === 'c-relics' ? 'Значок «Хранитель»' : null,
    is_permanent: m.permanent,
    sort_order: 1,
    is_active: true,
    created_at: isoAgo(90 * DAY),
    items_collected: row.collected,
    items_total: row.total,
    is_completed: row.collected >= row.total,
    reward_claimed: row.claimed,
  };
}

const COLLECTION_ITEMS: Record<string, { item: string; required: boolean; owned: string | null }[]> = {
  'c-tech': [
    { item: 'i-player', required: true, owned: 'v9' },
    { item: 'i-typewriter', required: true, owned: 'v6' },
    { item: 'i-radio', required: true, owned: 'v11' },
    { item: 'i-binocular', required: true, owned: null },
    { item: 'i-chronograph', required: true, owned: 'v1' },
  ],
  'c-cars': [
    { item: 'i-volga', required: true, owned: 'v5' },
    { item: 'i-pobeda', required: true, owned: null },
    { item: 'i-comet', required: false, owned: null },
    { item: 'i-arctica', required: false, owned: null },
    { item: 'i-aurora', required: false, owned: null },
  ],
  'c-cards': [
    { item: 'i-arctica', required: true, owned: 'v4' },
    { item: 'i-comet', required: true, owned: 'v2' },
    { item: 'i-aurora', required: true, owned: 'v8' },
    { item: 'i-compass', required: false, owned: 'v7' },
    { item: 'i-meteorite', required: true, owned: null },
  ],
  'c-relics': [
    { item: 'i-chervonets', required: true, owned: 'v3' },
    { item: 'i-pearl', required: true, owned: null },
    { item: 'i-compass', required: true, owned: 'v7' },
    { item: 'i-meteorite', required: true, owned: null },
    { item: 'i-poster', required: true, owned: null },
  ],
};

// ---------- Задания ----------

function quest(id: string): Quest {
  const meta: Record<string, { title: string; desc: string; type: string; target: number; cr: number; xp: number; endsIn: number }> = {
    q1: { title: 'Три покупки', desc: 'Совершите 3 покупки на рынке у других игроков.', type: 'daily', target: 3, cr: 400, xp: 50, endsIn: 14 * HOUR },
    q2: { title: 'Первый навар', desc: 'Продайте один предмет NPC-скупщику.', type: 'daily', target: 1, cr: 250, xp: 30, endsIn: 14 * HOUR },
    q3: { title: 'Пополнение полки', desc: 'Соберите 5 новых предметов за неделю.', type: 'weekly', target: 5, cr: 1200, xp: 150, endsIn: 5 * DAY },
    q4: { title: 'Честный обмен', desc: 'Совершите обмен с другим игроком.', type: 'weekly', target: 1, cr: 800, xp: 100, endsIn: 5 * DAY },
  };
  const m = meta[id];
  const row = state.quests.find((q) => q.id === id)!;
  return {
    id,
    title: m.title,
    description: m.desc,
    type: m.type,
    target_value: m.target,
    reward_cr: m.cr,
    reward_xp: m.xp,
    reward_item_id: null,
    starts_at: isoAgo(2 * DAY),
    ends_at: isoIn(m.endsIn),
    is_active: true,
    sort_order: 1,
    created_at: isoAgo(2 * DAY),
    progress: row.progress,
    claimed: row.claimed,
  };
}

// ---------- Достижения ----------

const ACHIEVEMENTS: AchievementWithProgress[] = [
  { id: 'a1', title: 'Первая сделка', description: 'Совершите покупки на рынке', category: 'trading', max_tier: 5, tier_requirements: {}, reward_cr: 300, reward_xp: 40, is_hidden: false, is_active: true, current_tier: 3, progress: 100, claimed_at: null },
  { id: 'a2', title: 'Коллекционер', description: 'Заполняйте коллекции предметами', category: 'collections', max_tier: 4, tier_requirements: {}, reward_cr: 500, reward_xp: 60, is_hidden: false, is_active: true, current_tier: 2, progress: 64, claimed_at: isoAgo(3 * DAY) },
  { id: 'a3', title: 'Торговец', description: 'Продавайте предметы и выставляйте лоты', category: 'trading', max_tier: 5, tier_requirements: {}, reward_cr: 400, reward_xp: 50, is_hidden: false, is_active: true, current_tier: 1, progress: 22, claimed_at: null },
  { id: 'a4', title: 'Магнат', description: 'Стройте и улучшайте предприятия', category: 'business', max_tier: 5, tier_requirements: {}, reward_cr: 900, reward_xp: 120, is_hidden: false, is_active: true, current_tier: 0, progress: 8, claimed_at: null },
  { id: 'a5', title: 'Хранитель', description: 'Соберите реликвии редкой серии', category: 'collections', max_tier: 3, tier_requirements: {}, reward_cr: 700, reward_xp: 90, is_hidden: false, is_active: true, current_tier: 2, progress: 80, claimed_at: isoAgo(6 * DAY) },
];

// ---------- NPC-магазин ----------

function npcShop() {
  return Object.entries(state.npcStock)
    .filter(([, stock]) => stock > 0)
    .map(([itemId, stock]) => {
      const it = byId(itemId);
      return {
        item_id: it.id,
        name: it.name,
        description: it.desc,
        rarity: it.rarity,
        price_cr: it.price,
        image_url: null,
        stock,
      };
    });
}

// ---------- Рынок ----------

function listing(id: string, itemId: string, seller: string, price: number, minutesAgo: number, instanceId: string | null = null, own = false): MarketplaceListing {
  const it = byId(itemId);
  return {
    id,
    seller_id: own ? DEMO_USER_ID : `u-${seller}`,
    seller_username: own ? USER_NAME : seller,
    item_instance_id: instanceId ?? '',
    item_name: it.name,
    item_description: it.desc,
    item_rarity: it.rarity,
    item_image_url: null,
    price,
    commission: Math.round(price * 0.05),
    status: 'active',
    created_at: isoAgo(minutesAgo * MIN),
    sold_at: null,
    buyer_id: null,
  };
}

const listingsState = [
  listing('l-1', 'i-volga', 'kira_t', 6200, 24),
  listing('l-2', 'i-meteorite', 'old_collector', 13500, 95),
  listing('l-3', 'i-poster', 'nick_andrey', 2800, 180),
  listing('l-4', 'i-aurora', USER_NAME, 5600, 320, 'v8', true),
  listing('l-5', 'i-binocular', 'mavr_77', 1250, 410),
  listing('l-6', 'i-compass', 'kira_t', 5100, 500),
  listing('l-7', 'i-radio', 'old_collector', 3400, 700),
];

// ---------- Обмены ----------

function trade(id: string): Trade {
  const meta: Record<string, { status: string; initiator: string; initiatorName: string; partner: string; partnerName: string; crI: number; crP: number; summary: string; ago: number }> = {
    t1: { status: 'pending', initiator: 'u-nick_andrey', initiatorName: 'nick_andrey', partner: DEMO_USER_ID, partnerName: USER_NAME, crI: 800, crP: 0, summary: 'Карта «Арктика» ⇄ Модель «Волга ГАЗ-21»', ago: 42 },
    t2: { status: 'pending', initiator: DEMO_USER_ID, initiatorName: USER_NAME, partner: 'u-kira_t', partnerName: 'kira_t', crI: 0, crP: 12000, summary: 'Червонец 1976 года ⇄ 12 000 CR', ago: 190 },
    t3: { status: 'completed', initiator: DEMO_USER_ID, initiatorName: USER_NAME, partner: 'u-old_collector', partnerName: 'old_collector', crI: 0, crP: 2600, summary: 'Плакат «Космос-75» ⇄ 2 600 CR', ago: 4320 },
  };
  const m = meta[id];
  return {
    id,
    initiator_id: m.initiator,
    partner_id: m.partner,
    status: m.status,
    cr_from_initiator: m.crI,
    cr_from_partner: m.crP,
    created_at: isoAgo(m.ago * MIN),
    updated_at: isoAgo(m.ago * MIN),
    completed_at: m.status === 'completed' ? isoAgo(m.ago * MIN) : null,
    items_summary: m.summary,
    initiator_name: m.initiatorName,
    partner_name: m.partnerName,
  };
}

// ---------- Предприятия ----------

function business(index: number, id: string, type: string, name: string, level: number, income: number, expenses: number, cap: number, efficiency: number): Business {
  return {
    id,
    owner_id: DEMO_USER_ID,
    type,
    name,
    level,
    income_per_interval: income,
    expenses_per_interval: expenses,
    capacity: 100,
    efficiency,
    last_calculated_at: isoAgo(20 * MIN),
    accumulated_income: state.businesses[index].acc,
    max_accumulated_income: cap,
    state: 'active',
    purchased_at: isoAgo((30 + index * 20) * DAY),
    updated_at: isoAgo(20 * MIN),
  };
}

const businessesState = [
  business(0, 'b1', 'shop', 'Кофейня «Арбат»', 3, 420, 180, 3360, 94),
  business(1, 'b2', 'production', 'Мастерская «Вектор»', 2, 260, 90, 2240, 87),
  business(2, 'b3', 'finance', 'Ломбард «Фортуна»', 1, 180, 60, 1680, 100),
];

// ---------- Уведомления и прочее ----------

const notifications: Notification[] = [
  { id: 'n1', user_id: DEMO_USER_ID, type: 'purchase', title: 'Объявление продано', message: 'kira_t купила «Карта „Северное сияние"»… нет — ваша карточка ещё на рынке. Новый лот: «Волга ГАЗ-21» от kira_t.', data: {}, is_read: false, sent_via_bot: false, created_at: isoAgo(18 * MIN) },
  { id: 'n2', user_id: DEMO_USER_ID, type: 'trade', title: 'Предложение обмена', message: 'nick_andrey предлагает: Карта «Арктика» + 800 CR за Модель «Волга ГАЗ-21».', data: {}, is_read: false, sent_via_bot: false, created_at: isoAgo(42 * MIN) },
  { id: 'n3', user_id: DEMO_USER_ID, type: 'event', title: 'Событие «Золотая неделя»', message: 'С завтрашнего дня комиссия рынка 0% и двойной XP за коллекции.', data: {}, is_read: false, sent_via_bot: false, created_at: isoAgo(5 * HOUR) },
  { id: 'n4', user_id: DEMO_USER_ID, type: 'achievement', title: 'Достижение доступно', message: '«Первая сделка» — ступень 3. Награда ждёт на странице достижений.', data: {}, is_read: true, sent_via_bot: true, created_at: isoAgo(26 * HOUR) },
  { id: 'n5', user_id: DEMO_USER_ID, type: 'feedback', title: 'Ответ поддержки', message: 'Ваше обращение рассмотрено: вопрос по комиссии рынка уточнён.', data: {}, is_read: true, sent_via_bot: false, created_at: isoAgo(3 * DAY) },
];

const settings: NotificationSettings = {
  user_id: DEMO_USER_ID,
  notifications_trades: true,
  notifications_exchanges: true,
  notifications_purchases: true,
  notifications_system: true,
  notifications_events: true,
  notifications_feedback: false,
};

const leaderboard: LeaderboardEntryResponse[] = [
  { username: 'old_collector', cr: 184500, level: 24 },
  { username: 'kira_t', cr: 96200, level: 18 },
  { username: 'nick_andrey', cr: 61700, level: 15 },
  { username: USER_NAME, cr: state.balance, level: 12 },
  { username: 'mavr_77', cr: 18050, level: 10 },
  { username: 'vova_t', cr: 9400, level: 7 },
];

// ---------- Мутации ----------

const balanceOf = (): Balance => ({ user_id: DEMO_USER_ID, cr: state.balance });

function spend(amount: number) {
  state.balance -= amount;
}
function earn(amount: number) {
  state.balance += amount;
}

let instSeq = 100;
function addInstance(itemId: string, acquiredFrom: string, pricePaid: number | null): InventoryItem {
  const n = ++instSeq;
  const item = inst(`v${n}`, itemId, 'new', acquiredFrom, pricePaid, 0);
  state.inventory.unshift(item);
  return item;
}

// ---------- API (демо) ----------

export const mock = {
  isDemo: true,

  async authenticate(_initData: string): Promise<InitDataResponse> {
    await wait(400);
    return {
      user_id: 777,
      internal_user_id: DEMO_USER_ID,
      username: USER_NAME,
      first_name: 'Максим',
      language_code: 'ru',
      is_bot: false,
      level: 12,
      xp: 2450,
      xp_to_next: 4000,
      rep: 820,
    };
  },

  async getBalance(): Promise<Balance> {
    await wait(150);
    return balanceOf();
  },

  async transferCr(amount: number, _to: string): Promise<Balance> {
    await wait();
    spend(amount);
    return balanceOf();
  },

  async getInventory(): Promise<InventoryItem[]> {
    await wait();
    return [...state.inventory];
  },

  async getCollections(): Promise<CollectionWithProgress[]> {
    await wait();
    return ['c-tech', 'c-cars', 'c-cards', 'c-relics'].map(collection);
  },

  async getCollectionItems(collectionId: string): Promise<CollectionItemDetail[]> {
    await wait(200);
    const rows = COLLECTION_ITEMS[collectionId] ?? [];
    const collectedIds = new Set(state.inventory.map((v) => v.item_id));
    return rows.map((r, i) => {
      const it = byId(r.item);
      const owned = collectedIds.has(r.item);
      const myInstance = owned ? state.inventory.find((v) => v.item_id === r.item) : null;
      return {
        item_id: r.item,
        is_required: r.required,
        sort_order: i,
        name: it.name,
        description: it.desc,
        rarity: it.rarity,
        base_price: it.price,
        image_url: null,
        instance_id: owned ? myInstance!.id : null,
        owner_id: owned ? DEMO_USER_ID : null,
        condition: owned ? myInstance!.condition : null,
        acquired_at: owned ? myInstance!.acquired_at : null,
      };
    });
  },

  async claimCollection(collectionId: string): Promise<CollectionReward> {
    await wait(400);
    const row = state.collections.find((c) => c.id === collectionId)!;
    const col = collection(collectionId);
    row.claimed = true;
    earn(col.reward_cr);
    return { cr: col.reward_cr, xp: col.reward_xp, item_id: null, special: col.reward_special };
  },

  async getQuests(): Promise<Quest[]> {
    await wait();
    return ['q1', 'q2', 'q3', 'q4'].map(quest);
  },

  async claimQuest(questId: string): Promise<QuestReward> {
    await wait(400);
    const row = state.quests.find((q) => q.id === questId)!;
    const q = quest(questId);
    row.claimed = true;
    earn(q.reward_cr);
    return { cr: q.reward_cr, xp: q.reward_xp, item_id: null };
  },

  async getAchievements(): Promise<AchievementWithProgress[]> {
    await wait();
    return ACHIEVEMENTS.map((a) => ({ ...a }));
  },

  async getNpcShop() {
    await wait();
    return npcShop();
  },

  async buyFromNpc(itemId: string): Promise<NpcPurchaseResult> {
    await wait(400);
    const it = byId(itemId);
    spend(it.price);
    state.npcStock[itemId] = Math.max(0, (state.npcStock[itemId] ?? 0) - 1);
    const instance = addInstance(itemId, 'NPC-магазин', it.price);
    return { item_instance: instance, price_cr: it.price, balance_after_cr: state.balance };
  },

  async sellToNpc(instanceId: string): Promise<NpcSaleResult> {
    await wait(400);
    const idx = state.inventory.findIndex((v) => v.id === instanceId);
    const v = state.inventory[idx];
    const price = Math.round(v.item_base_price / 2);
    state.inventory.splice(idx, 1);
    earn(price);
    return { item_id: v.item_id, item_name: v.item_name, sell_price_cr: price, balance_after_cr: state.balance };
  },

  async getMarketplace(): Promise<MarketplaceListing[]> {
    await wait();
    return listingsState.filter((l) => l.status === 'active').map((l) => ({ ...l }));
  },

  async createListing(instanceId: string, price: number): Promise<MarketplaceListing> {
    await wait(300);
    const v = state.inventory.find((x) => x.id === instanceId)!;
    v.is_listed = true;
    const l = listing(`l-${Date.now()}`, v.item_id, USER_NAME, price, 0, instanceId, true);
    listingsState.unshift(l);
    return { ...l };
  },

  async buyListing(listingId: string): Promise<MarketplacePurchaseResult> {
    await wait(400);
    const l = listingsState.find((x) => x.id === listingId)!;
    l.status = 'sold';
    l.sold_at = new Date().toISOString();
    l.buyer_id = DEMO_USER_ID;
    if (l.item_instance_id) {
      const mine = state.inventory.find((v) => v.id === l.item_instance_id);
      if (mine) state.inventory = state.inventory.filter((v) => v.id !== mine.id);
      addInstance(l.item_name ? byName(l.item_name).id : 'i-poster', `Рынок · ${l.seller_username}`, l.price);
    }
    spend(l.price);
    return { listing_id: l.id, buyer_id: DEMO_USER_ID, price: l.price, commission: l.commission, balance_after_cr: state.balance };
  },

  async cancelListing(listingId: string): Promise<void> {
    await wait(300);
    const l = listingsState.find((x) => x.id === listingId);
    if (l) {
      l.status = 'cancelled';
      const v = state.inventory.find((x) => x.id === l.item_instance_id);
      if (v) {
        v.is_listed = false;
        v.listing_id = null;
      }
    }
  },

  async getTrades(): Promise<Trade[]> {
    await wait();
    return state.trades.map((t) => trade(t.id)).filter((t) => tradeVisible(t));
  },

  async acceptTrade(tradeId: string): Promise<Trade> {
    await wait(400);
    state.trades.find((t) => t.id === tradeId)!.status = 'completed';
    const t = trade(tradeId);
    t.status = 'completed';
    const incoming = t.cr_from_initiator;
    const outgoing = t.cr_from_partner;
    if (incoming) earn(incoming);
    if (outgoing) spend(outgoing);
    return t;
  },

  async rejectTrade(tradeId: string): Promise<Trade> {
    await wait(300);
    state.trades.find((t) => t.id === tradeId)!.status = 'rejected';
    const t = trade(tradeId);
    t.status = 'rejected';
    return t;
  },

  async cancelTrade(tradeId: string): Promise<Trade> {
    await wait(300);
    state.trades.find((t) => t.id === tradeId)!.status = 'cancelled';
    const t = trade(tradeId);
    t.status = 'cancelled';
    return t;
  },

  async getBusinesses(): Promise<Business[]> {
    await wait();
    return businessesState.map((b) => ({ ...b }));
  },

  async createBusiness(data: CreateBusinessRequest): Promise<Business> {
    await wait(450);
    spend(data.cost);
    const idx = state.businesses.push({ acc: 0 }) - 1;
    const b = business(idx, `b${idx + 1}`, data.type, data.name, 1, Math.round(data.cost * 0.035), Math.round(data.cost * 0.012), Math.round(data.cost * 0.14), 90);
    businessesState.push(b);
    return { ...b };
  },

  async upgradeBusiness(businessId: string, cost: number): Promise<Business> {
    await wait(450);
    const b = businessesState.find((x) => x.id === businessId)!;
    spend(cost);
    b.level += 1;
    b.income_per_interval = Math.round(b.income_per_interval * 1.25);
    b.max_accumulated_income = Math.round(b.max_accumulated_income * 1.25);
    return { ...b };
  },

  async claimBusinessIncome(businessId: string): Promise<Business> {
    await wait(400);
    const idx = businessesState.findIndex((x) => x.id === businessId);
    const b = businessesState[idx];
    earn(state.businesses[idx].acc);
    state.businesses[idx].acc = 0;
    b.accumulated_income = 0;
    b.last_calculated_at = new Date().toISOString();
    return { ...b };
  },

  async getNotifications(): Promise<Notification[]> {
    await wait(180);
    return notifications.map((n) => ({ ...n }));
  },

  async getSettings(): Promise<NotificationSettings> {
    await wait(180);
    return { ...settings };
  },

  async updateSettings(patch: Partial<NotificationSettings>): Promise<NotificationSettings> {
    await wait(220);
    Object.assign(settings, patch);
    return { ...settings };
  },

  async getLeaderboard(): Promise<LeaderboardEntryResponse[]> {
    await wait(220);
    const me = leaderboard.find((l) => l.username === USER_NAME)!;
    me.cr = state.balance;
    return [...leaderboard].sort((a, b) => b.cr - a.cr).map((l) => ({ ...l }));
  },

  // ---------- КАЗИНО (демо; эндпоинты бэкенда появятся позже) ----------

  /** Краш: списываем ставку и разыгрываем точку краша. P(краш ≥ x) = 0.90/x, преимущество заведения 10%. */
  async casinoCrashStart(bet: number): Promise<CrashStartResult> {
    await wait(150);
    if (!Number.isFinite(bet) || bet <= 0) throw new Error('Ставка должна быть больше нуля');
    if (bet > state.balance) throw new Error('Недостаточно CR на балансе');
    spend(bet);
    const u = Math.random();
    let crash = 0.9 / (1 - u);
    if (crash < 1) crash = 1;
    crash = Math.min(100, Math.floor(crash * 100) / 100);
    const roundId = `cr-${Date.now()}-${Math.floor(Math.random() * 10000)}`;
    state.crashRounds[roundId] = { bet, crashAt: crash, startedAt: Date.now() } as { bet: number; crashAt: number };
    return { round_id: roundId, balance_after: state.balance };
  },

  /** Статус раунда без раскрытия crashAt до взрыва. */
  async casinoCrashStatus(roundId: string): Promise<{ crashed: boolean; multiplier: number; crash_at?: number; balance_after: number }> {
    const r = state.crashRounds[roundId] as { bet: number; crashAt: number; startedAt?: number } | undefined;
    if (!r) return { crashed: true, multiplier: 1, crash_at: 1, balance_after: state.balance };
    const elapsed = (Date.now() - (r.startedAt ?? Date.now())) / 1000;
    const m = Math.round(Math.exp(0.12 * elapsed) * 100) / 100;
    if (m >= r.crashAt) {
      delete state.crashRounds[roundId];
      return { crashed: true, multiplier: r.crashAt, crash_at: r.crashAt, balance_after: state.balance };
    }
    return { crashed: false, multiplier: m, balance_after: state.balance };
  },

  /** Краш: забрать по множителю до краша. */
  async casinoCrashCashout(roundId: string, multiplier: number): Promise<CrashCashoutResult> {
    await wait(100);
    const r = state.crashRounds[roundId];
    if (!r) throw new Error('Раунд не найден');
    const won = multiplier < r.crashAt;
    const payout = won ? Math.floor(r.bet * multiplier) : 0;
    if (won) earn(payout);
    const crash_at = r.crashAt;
    delete state.crashRounds[roundId];
    return { won, multiplier: won ? multiplier : crash_at, crash_at, payout, balance_after: state.balance };
  },

  /** Кейс за 300 CR: таблица наград с преимуществом заведения ~10%. */
  async casinoOpenCase(): Promise<CaseReward> {
    await wait(250);
    const cost = 300;
    if (cost > state.balance) throw new Error('Недостаточно CR на балансе');
    spend(cost);
    const table: { kind: 'cr' | 'item'; cr?: number; item_id?: string; w: number }[] = [
      { kind: 'cr', cr: 50, w: 32 },
      { kind: 'cr', cr: 100, w: 26 },
      { kind: 'cr', cr: 200, w: 20 },
      { kind: 'cr', cr: 400, w: 14 },
      { kind: 'cr', cr: 900, w: 6 },
      { kind: 'cr', cr: 2000, w: 1.8 },
      { kind: 'item', item_id: 'i-chronograph', w: 0.2 },
    ];
    const total = table.reduce((s, t) => s + t.w, 0);
    let roll = Math.random() * total;
    let picked = table[0];
    for (const t of table) {
      roll -= t.w;
      if (roll <= 0) {
        picked = t;
        break;
      }
    }
    if (picked.kind === 'item' && picked.item_id) {
      const it = byId(picked.item_id);
      addInstance(picked.item_id, 'Кейс', null);
      return { kind: 'item', item_name: it.name, item_rarity: it.rarity, balance_after: state.balance };
    }
    earn(picked.cr ?? 0);
    return { kind: 'cr', cr: picked.cr ?? 0, balance_after: state.balance };
  },
};

/** Награда кейса. */
export interface CaseReward {
  kind: 'cr' | 'item';
  cr?: number;
  item_name?: string;
  item_rarity?: string;
  balance_after: number;
}

export interface CrashStartResult {
  round_id: string;
  balance_after: number;
}

export interface CrashCashoutResult {
  won: boolean;
  multiplier?: number;
  crash_at?: number;
  payout: number;
  balance_after: number;
}

function byName(name: string): CatalogEntry {
  return CATALOG.find((c) => c.name === name) ?? CATALOG[0];
}

function tradeVisible(t: Trade): boolean {
  return t.status === 'pending' || t.status === 'completed';
}

// События — только для демо (реального эндпоинта пока нет)
export interface DemoEvent {
  id: string;
  title: string;
  description: string;
  status: 'live' | 'soon';
  bonus: string;
  ends_at?: string;
  starts_at?: string;
}export async function getDemoEvents(): Promise<DemoEvent[]> {
  await wait(200);
  return [
    { id: 'e1', title: 'Золотая неделя', description: 'Комиссия рынка 0% и двойной XP за коллекции. Успейте выгодно продать.', status: 'live', bonus: '0% комиссия · x2 XP', ends_at: isoIn(2 * DAY + 6 * HOUR) },
    { id: 'e2', title: 'Охота за реликвиями', description: 'В NPC-магазине появятся редкие артефакты из закрытых серий.', status: 'soon', bonus: 'Новые предметы', starts_at: isoIn(5 * DAY) },
  ];
}
