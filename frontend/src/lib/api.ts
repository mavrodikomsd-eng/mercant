/// API-клиент для взаимодействия с бэкендом MERCANT.
/// Все запросы идут на реальный сервер. При VITE_MOCK=1 каждый вызов
/// уходит в демо-данные (lib/mock.ts) — сигнатуры полностью совпадают.

import { mock, DEMO_DELTA_7D as mockDelta7d } from './mock';

const API_BASE_URL =
  import.meta.env.VITE_API_BASE_URL || (import.meta.env.PROD ? '/api' : 'http://localhost:8080');

export const IS_MOCK: boolean = import.meta.env.VITE_MOCK === '1';

async function request(path: string, options: RequestInit = {}): Promise<Response> {
  const url = `${API_BASE_URL}${path}`;
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(options.headers as Record<string, string>),
  };

  const response = await fetch(url, {
    ...options,
    headers,
  });

  if (!response.ok) {
    const errorText = await response.text().catch(() => 'Неизвестная ошибка');
    let parsedMsg: string | null = null;
    try {
      const parsed = JSON.parse(errorText) as { error?: string };
      if (parsed?.error) parsedMsg = parsed.error;
    } catch {
      // не JSON — оставляем исходный текст
    }
    if (parsedMsg) throw new Error(parsedMsg);
    throw new Error(`Ошибка API ${response.status}: ${errorText}`);
  }

  return response;
}

export async function get<T>(path: string, extraHeaders?: Record<string, string>): Promise<T> {
  const response = await request(path, { method: 'GET', headers: extraHeaders });
  return response.json();
}

export async function post<T>(path: string, body?: unknown, extraHeaders?: Record<string, string>): Promise<T> {
  const response = await request(path, {
    method: 'POST',
    body: body ? JSON.stringify(body) : undefined,
    headers: { ...initDataHeader(), ...extraHeaders },
  });
  return response.json();
}

/** Свежая подписанная сессия Telegram — сервер считает это единственным документом о личности. */
function initDataHeader(): Record<string, string> {
  const init = (typeof window !== 'undefined' && window.Telegram?.WebApp?.initData) || '';
  return { 'X-Init-Data': init };
}

// ---------- AUTH ----------

export interface InitDataRequest {
  init_data: string;
}

export interface InitDataResponse {
  user_id: number;
  internal_user_id: string;
  username: string | null;
  first_name: string | null;
  language_code: string | null;
  is_bot: boolean;
  /** Заполняется бэкендом по мере появления; в демо-режиме задано всегда. */
  level?: number;
  xp?: number;
  xp_to_next?: number;
  rep?: number;
  /** Часы в игре — сервер копит их по пингам присутствия. */
  hours_in_game?: number;
  /** Premium активен. */
  is_premium?: boolean;
  /** Администратор (по числовому telegram_id на сервере). */
  is_admin?: boolean;
}

export async function authenticate(initData: string): Promise<InitDataResponse> {
  if (IS_MOCK) return mock.authenticate(initData);
  return post<InitDataResponse>('/auth/initdata', { init_data: initData });
}

// ---------- BALANCES ----------

export interface Balance {
  user_id: string;
  cr: number;
}

/** Сводка кошелька: баланс и изменение за 7 дней (дельту отдаёт демо; на реальном API появится позже). */
export interface WalletSummary {
  cr: number;
  delta_7d: number;
}

export async function getBalance(userId: string): Promise<Balance> {
  if (IS_MOCK) return mock.getBalance();
  return get<Balance>(`/balances/${userId}`);
}

export async function getWalletSummary(userId: string): Promise<WalletSummary> {
  if (IS_MOCK) {
    const b = await mock.getBalance();
    return { cr: b.cr, delta_7d: mockDelta7d };
  }
  const b = await get<Balance>(`/balances/${userId}`);
  return { cr: b.cr, delta_7d: 0 };
}

export interface CreditRequest {
  user_id: string;
  amount: number;
  description: string;
  idempotency_key?: string;
}

export async function creditBalance(data: CreditRequest): Promise<Balance> {
  return post<Balance>('/balances/credit', data);
}

export interface DebitRequest {
  user_id: string;
  amount: number;
  description: string;
  idempotency_key?: string;
}

export async function debitBalance(data: DebitRequest): Promise<Balance> {
  return post<Balance>('/balances/debit', data);
}

export interface TransferRequest {
  from_user_id: string;
  to_user_id: string;
  amount: number;
  description: string;
  idempotency_key?: string;
}

export interface TransferResult {
  from: Balance;
  to: Balance;
}

export async function transferCr(data: TransferRequest): Promise<TransferResult> {
  if (IS_MOCK) {
    await mock.transferCr(data.amount, data.to_user_id);
    const from = { user_id: data.from_user_id, cr: 0 };
    return { from, to: { user_id: data.to_user_id, cr: 0 } };
  }
  // Личность отправителя сервер берёт из подписанной сессии; from_user_id в теле игнорируется.
  return post<TransferResult>('/balances/transfer', data, initDataHeader());
}

// ---------- ITEMS ----------

export interface Item {
  id: string;
  category_id: string | null;
  name: string;
  description: string | null;
  rarity: string;
  base_price: number;
  image_url: string | null;
  collection_id: string | null;
  origin: string | null;
  attributes: Record<string, unknown>;
  is_tradable: boolean;
  is_sellable_to_npc: boolean;
  is_active: boolean;
  available_until?: string | null;
  created_at: string;
  updated_at: string;
}

export async function getItems(): Promise<Item[]> {
  return get<Item[]>('/items');
}

export async function getItem(id: string): Promise<Item> {
  return get<Item>(`/items/${id}`);
}

// ---------- INVENTORY ----------

export interface InventoryItem {
  id: string;
  item_id: string;
  owner_id: string;
  condition: string;
  acquired_at: string;
  acquired_from: string;
  price_paid: number | null;
  is_listed: boolean;
  is_locked?: boolean;
  listing_id: string | null;
  created_at: string;
  updated_at: string;
  item_name: string;
  item_description: string | null;
  item_rarity: string;
  item_base_price: number;
  item_image_url: string | null;
  item_collection_id: string | null;
  item_origin: string | null;
  item_attributes: Record<string, unknown>;
  item_is_tradable: boolean;
  item_is_sellable_to_npc: boolean;
  item_is_active: boolean;
  item_created_at: string;
  item_updated_at: string;
}

export async function getInventory(userId: string): Promise<InventoryItem[]> {
  if (IS_MOCK) return mock.getInventory();
  return get<InventoryItem[]>(`/inventory/${userId}`);
}

export interface CreateItemInstanceRequest {
  item_id: string;
  owner_id: string;
  acquired_from: string;
  price_paid?: number;
}

export async function createItemInstance(data: CreateItemInstanceRequest): Promise<InventoryItem> {
  return post<InventoryItem>('/items/instances', data);
}

// ---------- COLLECTIONS ----------

export interface CollectionWithProgress {
  id: string;
  name: string;
  description: string | null;
  image_url: string | null;
  reward_cr: number;
  reward_xp: number;
  reward_item_id: string | null;
  reward_special: string | null;
  is_permanent: boolean;
  sort_order: number;
  is_active: boolean;
  created_at: string;
  items_collected: number;
  items_total: number;
  is_completed: boolean;
  reward_claimed: boolean;
}

export async function getCollectionsWithProgress(userId: string): Promise<CollectionWithProgress[]> {
  if (IS_MOCK) return mock.getCollections();
  return post<CollectionWithProgress[]>('/collections', { user_id: userId });
}

export interface CollectionItemDetail {
  item_id: string;
  is_required: boolean;
  sort_order: number;
  name: string;
  description: string | null;
  rarity: string;
  base_price: number;
  image_url: string | null;
  instance_id: string | null;
  owner_id: string | null;
  condition: string | null;
  acquired_at: string | null;
}

export async function getCollectionItems(collectionId: string, userId: string): Promise<CollectionItemDetail[]> {
  if (IS_MOCK) return mock.getCollectionItems(collectionId);
  return post<CollectionItemDetail[]>(`/collections/${collectionId}/items`, { user_id: userId });
}

export interface ClaimCollectionRewardRequest {
  user_id: string;
}

export interface CollectionReward {
  cr: number;
  xp: number;
  item_id: string | null;
  special: string | null;
}

export async function claimCollectionReward(collectionId: string, userId: string): Promise<CollectionReward> {
  if (IS_MOCK) return mock.claimCollection(collectionId);
  return post<CollectionReward>(`/collections/${collectionId}/claim`, { user_id: userId });
}

// ---------- QUESTS ----------

export interface Quest {
  id: string;
  title: string;
  description: string | null;
  type: string;
  target_value: number;
  reward_cr: number;
  reward_xp: number;
  reward_item_id: string | null;
  starts_at: string;
  ends_at: string;
  is_active: boolean;
  sort_order: number;
  created_at: string;
  /** Прогресс и отметка получения: в демо заданы; на реальном API появятся позже. */
  progress?: number;
  claimed?: boolean;
}

export async function getActiveQuests(): Promise<Quest[]> {
  if (IS_MOCK) return mock.getQuests();
  // С сессией бэкенд отдаёт прогресс по счётчикам и отметку клейма
  return get<Quest[]>('/quests', initDataHeader());
}

export async function getQuest(id: string): Promise<Quest> {
  return get<Quest>(`/quests/${id}`);
}

export interface QuestReward {
  cr: number;
  xp: number;
  item_id: string | null;
}

export async function claimQuestReward(questId: string, userId: string): Promise<QuestReward> {
  if (IS_MOCK) return mock.claimQuest(questId);
  return post<QuestReward>(`/quests/${questId}/claim`, { user_id: userId });
}

// ---------- ACHIEVEMENTS ----------

export interface AchievementWithProgress {
  id: string;
  title: string;
  description: string | null;
  category: string;
  max_tier: number;
  tier_requirements: Record<string, unknown>;
  reward_cr: number;
  reward_xp: number;
  is_hidden: boolean;
  is_active: boolean;
  current_tier: number;
  progress: number;
  claimed_at: string | null;
}

export async function getAchievementsWithProgress(userId: string): Promise<AchievementWithProgress[]> {
  if (IS_MOCK) return mock.getAchievements();
  return post<AchievementWithProgress[]>('/achievements', { user_id: userId });
}

// ---------- NPC ----------

export interface NpcShopItem {
  item_id: string;
  name: string;
  description: string | null;
  rarity: string;
  price_cr: number;
  image_url: string | null;
  stock: number | null;
  /** Ежедневный множитель спроса скупщика: 2.0 / 1.5 / 1.0 / 0.35. */
  npc_sell_mult?: number;
  /** Сколько скупщик заплатит сегодня за этот предмет. */
  npc_sell_price?: number;
}

export async function getNpcShop(): Promise<NpcShopItem[]> {
  if (IS_MOCK) return mock.getNpcShop();
  return get<NpcShopItem[]>('/npc/shop');
}

export interface NpcBuyRequest {
  user_id: string;
  item_id: string;
}

export interface NpcPurchaseResult {
  item_instance: InventoryItem;
  price_cr: number;
  balance_after_cr: number;
}

export async function buyFromNpc(data: NpcBuyRequest): Promise<NpcPurchaseResult> {
  if (IS_MOCK) return mock.buyFromNpc(data.item_id);
  return post<NpcPurchaseResult>('/npc/buy', data);
}

export interface NpcSellRequest {
  user_id: string;
  instance_id: string;
}

export interface NpcSaleResult {
  item_id: string;
  item_name: string;
  sell_price_cr: number;
  balance_after_cr: number;
}

export async function sellToNpc(data: NpcSellRequest): Promise<NpcSaleResult> {
  if (IS_MOCK) return mock.sellToNpc(data.instance_id);
  return post<NpcSaleResult>('/npc/sell', data);
}

// ---------- MARKETPLACE ----------

export interface MarketplaceListing {
  id: string;
  seller_id: string;
  seller_username: string | null;
  item_instance_id: string;
  item_name: string;
  item_description: string | null;
  item_rarity: string;
  item_image_url: string | null;
  price: number;
  commission: number;
  status: string;
  created_at: string;
  sold_at: string | null;
  buyer_id: string | null;
}

export async function getMarketplace(): Promise<MarketplaceListing[]> {
  if (IS_MOCK) return mock.getMarketplace();
  return get<MarketplaceListing[]>('/marketplace');
}

export interface CreateListingRequest {
  seller_id: string;
  item_instance_id: string;
  price: number;
}

export async function createListing(data: CreateListingRequest): Promise<MarketplaceListing> {
  if (IS_MOCK) return mock.createListing(data.item_instance_id, data.price);
  return post<MarketplaceListing>('/marketplace/listings', data);
}

export interface BuyListingRequest {
  buyer_id: string;
  idempotency_key?: string;
}

export interface MarketplacePurchaseResult {
  listing_id: string;
  buyer_id: string;
  price: number;
  commission: number;
  balance_after_cr: number;
}

export async function buyListing(listingId: string, data: BuyListingRequest): Promise<MarketplacePurchaseResult> {
  if (IS_MOCK) return mock.buyListing(listingId);
  return post<MarketplacePurchaseResult>(`/marketplace/listings/${listingId}/buy`, data);
}

export interface CancelListingRequest {
  seller_id: string;
}

export async function cancelListing(listingId: string, sellerId: string): Promise<void> {
  if (IS_MOCK) return mock.cancelListing(listingId);
  return post<void>(`/marketplace/listings/${listingId}/cancel`, { seller_id: sellerId });
}

// ---------- TRADES ----------

export interface Trade {
  id: string;
  initiator_id: string;
  partner_id: string;
  status: string;
  cr_from_initiator: number;
  cr_from_partner: number;
  created_at: string;
  updated_at: string;
  completed_at: string | null;
  /** Имена и сводка предметов: в демо заданы; на реальном API появятся позже. */
  items_summary?: string;
  initiator_name?: string;
  partner_name?: string;
}

export interface CreateTradeRequest {
  initiator_id: string;
  partner_id: string;
  cr_from_initiator?: number;
  cr_from_partner?: number;
  item_instance_ids_from_initiator: string[];
  item_instance_ids_from_partner: string[];
}

export async function getTrades(userId: string): Promise<Trade[]> {
  if (IS_MOCK) return mock.getTrades();
  return get<Trade[]>(`/trades?user_id=${encodeURIComponent(userId)}`, initDataHeader());
}

export async function createTrade(data: CreateTradeRequest): Promise<Trade> {
  return post<Trade>('/trades', data);
}

export interface AcceptTradeRequest {
  acceptor_id: string;
  idempotency_key?: string;
}

export async function acceptTrade(tradeId: string, data: AcceptTradeRequest): Promise<Trade> {
  if (IS_MOCK) return mock.acceptTrade(tradeId);
  return post<Trade>(`/trades/${tradeId}/accept`, data);
}

export interface RejectTradeRequest {
  user_id: string;
}

export async function rejectTrade(tradeId: string, userId: string): Promise<Trade> {
  if (IS_MOCK) return mock.rejectTrade(tradeId);
  return post<Trade>(`/trades/${tradeId}/reject`, { user_id: userId });
}

export interface CancelTradeRequest {
  user_id: string;
}

export async function cancelTrade(tradeId: string, userId: string): Promise<Trade> {
  if (IS_MOCK) return mock.cancelTrade(tradeId);
  return post<Trade>(`/trades/${tradeId}/cancel`, { user_id: userId });
}

// ---------- BUSINESSES ----------

export interface Business {
  id: string;
  owner_id: string;
  type: string;
  name: string;
  level: number;
  income_per_interval: number;
  expenses_per_interval: number;
  capacity: number;
  efficiency: number;
  last_calculated_at: string | null;
  accumulated_income: number;
  max_accumulated_income: number;
  state: string;
  purchased_at: string;
  updated_at: string;
}

export interface CreateBusinessRequest {
  owner_id: string;
  type: string;
  name: string;
  cost: number;
}

export interface UpgradeBusinessRequest {
  business_id: string;
  owner_id: string;
  upgrade_type: string;
  cost: number;
  effect: Record<string, unknown>;
}

export async function getBusinesses(userId: string): Promise<Business[]> {
  if (IS_MOCK) return mock.getBusinesses();
  return get<Business[]>(`/businesses/${userId}`);
}

export async function createBusiness(data: CreateBusinessRequest): Promise<Business> {
  if (IS_MOCK) return mock.createBusiness(data);
  return post<Business>('/businesses', data);
}

export async function upgradeBusiness(businessId: string, data: UpgradeBusinessRequest): Promise<Business> {
  if (IS_MOCK) return mock.upgradeBusiness(businessId, data.cost);
  return post<Business>(`/businesses/${businessId}/upgrade`, data);
}

export interface ClaimBusinessIncomeRequest {
  business_id: string;
  user_id: string;
}

export async function claimBusinessIncome(businessId: string, userId: string): Promise<Business> {
  if (IS_MOCK) return mock.claimBusinessIncome(businessId);
  return post<Business>(`/businesses/${businessId}/${userId}/claim-income`, {});
}

// ---------- NOTIFICATIONS ----------

export interface Notification {
  id: string;
  user_id: string;
  type: string;
  title: string;
  message: string;
  data: Record<string, unknown> | null;
  is_read: boolean;
  sent_via_bot: boolean;
  created_at: string;
}

export async function getNotifications(userId: string): Promise<Notification[]> {
  if (IS_MOCK) return mock.getNotifications();
  return get<Notification[]>(`/notifications/${userId}`);
}

export interface NotificationSettings {
  user_id: string;
  notifications_trades: boolean;
  notifications_exchanges: boolean;
  notifications_purchases: boolean;
  notifications_system: boolean;
  notifications_events: boolean;
  notifications_feedback: boolean;
}

export interface UpdateNotificationSettingsRequest {
  user_id: string;
  notifications_trades?: boolean;
  notifications_exchanges?: boolean;
  notifications_purchases?: boolean;
  notifications_system?: boolean;
  notifications_events?: boolean;
  notifications_feedback?: boolean;
}

export async function getNotificationSettings(userId: string): Promise<NotificationSettings> {
  if (IS_MOCK) return mock.getSettings();
  return get<NotificationSettings>(`/settings/notifications?user_id=${userId}`);
}

export async function updateNotificationSettings(data: UpdateNotificationSettingsRequest): Promise<NotificationSettings> {
  if (IS_MOCK) {
    const { user_id, ...patch } = data;
    return mock.updateSettings(patch);
  }
  // Контракт бэкенда: параметры обновления — в query string.
  const qs = new URLSearchParams();
  Object.entries(data).forEach(([k, v]) => qs.set(k, String(v)));
  return post<NotificationSettings>(`/settings/notifications?${qs.toString()}`, {});
}

// ---------- FEEDBACK (баг-баунти) ----------

export interface BugReportResult {
  id: string;
  status: string;
  message: string;
}

/** Отправить обратную связь: kind = bug | idea | complaint | other. */
export async function createFeedback(kind: string, description: string): Promise<BugReportResult> {
  if (IS_MOCK) return { id: 'demo', status: 'new', message: 'Отчёт принят' };
  return post<BugReportResult>('/feedback/bug', { kind, description });
}

// ---------- REWARDS (ежедневный дроп) ----------

export interface DailyStatus {
  available: boolean;
  next_claim_at: string | null;
}

export interface DailyRewardResult {
  item_name: string;
  rarity: string;
  next_claim_at: string;
}

/** Статус ежедневного дропа (идентичность — из подписанной сессии). */
export async function getDailyStatus(userId: string): Promise<DailyStatus> {
  if (IS_MOCK) return { available: true, next_claim_at: null };
  return get<DailyStatus>('/rewards/daily', initDataHeader());
}

/** Забрать ежедневный дроп (раз в 24 часа; редкость решает сервер). */
export async function claimDaily(userId: string): Promise<DailyRewardResult> {
  if (IS_MOCK) {
    return {
      item_name: 'Карта «Арктика»',
      rarity: 'epic',
      next_claim_at: new Date(Date.now() + 86_400_000).toISOString(),
    };
  }
  return post<DailyRewardResult>('/rewards/daily', {}, initDataHeader());
}

// ---------- REFERRALS ----------

export interface ReferralStats {
  invited: number;
  earned_cr: number;
}

export async function getReferralStats(userId: string): Promise<ReferralStats> {
  if (IS_MOCK) return { invited: 0, earned_cr: 0 };
  return get<ReferralStats>('/rewards/referral', initDataHeader());
}

// ---------- LEADERBOARD ----------

export interface LeaderboardEntryResponse {
  username: string | null;
  cr: number;
  level: number;
  /** Часы в игре. */
  hours_in_game?: number;
  /** Premium активен. */
  is_premium?: boolean;
  /** Администратор (по числовому telegram_id на сервере). */
  is_admin?: boolean;
}

export async function getLeaderboard(): Promise<LeaderboardEntryResponse[]> {
  if (IS_MOCK) return mock.getLeaderboard();
  return get<LeaderboardEntryResponse[]>('/auth/leaderboard');
}

// ---------- PRESENCE (время в игре) ----------

/** Пинг присутствия: сервер копит время в игре (шаг ≤ 600 с), возвращает суммарные часы. */
export async function presence(): Promise<number> {
  const r = await post<{ hours_in_game: number }>('/presence', {}, initDataHeader());
  return r.hours_in_game;
}

// ---------- CASINO (эндпоинты бэкенда в планах; в демо работает mock) ----------

export interface CrashStartResult {
  round_id: string;
  balance_after: number;
}

export interface CrashStatusResult {
  crashed: boolean;
  multiplier: number;
  crash_at?: number;
  balance_after: number;
}

export interface CrashCashoutResult {
  won: boolean;
  multiplier?: number;
  crash_at?: number;
  payout: number;
  balance_after: number;
}

export interface CaseReward {
  kind: 'cr' | 'item';
  cr?: number;
  item_name?: string;
  item_rarity?: string;
  balance_after: number;
}

/** Начать краш-раунд: сервер списывает ставку и заранее выбирает точку краша (клиенту не раскрывается). */
export async function casinoCrashStart(userId: string, bet: number): Promise<CrashStartResult> {
  if (IS_MOCK) return mock.casinoCrashStart(bet);
  return post<CrashStartResult>('/casino/crash/start', { user_id: userId, bet }, initDataHeader());
}

/** Проверить статус активного краш-раунда без раскрытия точки краша до взрыва. */
export async function casinoCrashStatus(roundId: string): Promise<CrashStatusResult> {
  if (IS_MOCK) return mock.casinoCrashStatus(roundId);
  return get<CrashStatusResult>(`/casino/crash/${roundId}/status`, initDataHeader());
}

/** Забрать выигрыш: сервер сам считает множитель от времени старта — клиентский не учитывается. */
export async function casinoCrashCashout(userId: string, roundId: string, multiplier: number): Promise<CrashCashoutResult> {
  if (IS_MOCK) return mock.casinoCrashCashout(roundId, multiplier);
  return post<CrashCashoutResult>(`/casino/crash/${roundId}/cashout`, { user_id: userId, multiplier }, initDataHeader());
}

/** Открыть кейс (300 CR): награда выбирается сервером до анимации. */
export async function casinoOpenCase(userId: string, caseId: string): Promise<CaseReward> {
  if (IS_MOCK) return mock.casinoOpenCase();
  return post<CaseReward>('/casino/case/open', { user_id: userId, case_id: caseId }, initDataHeader());
}

export interface WheelSpinResult {
  multiplier: number;
  payout: number;
  balance_after: number;
}

/** Крутить колесо фортуны: сектор выбирается сервером до анимации. */
export async function casinoWheelSpin(userId: string, bet: number): Promise<WheelSpinResult> {
  if (IS_MOCK) return { multiplier: 2, payout: bet * 2, balance_after: 0 };
  return post<WheelSpinResult>('/casino/wheel/spin', { user_id: userId, bet }, initDataHeader());
}

// ---------- STREAK (стрик входов) ----------

export interface StreakStatus {
  streak: number;
  available: boolean;
  today_day: number;
  reward_cr: number;
}

export interface StreakClaimResult {
  streak: number;
  reward_cr: number;
}

/** Статус стрика входов (награда за каждый день, день 7+ = максимум 1000 CR). */
export async function getStreakStatus(): Promise<StreakStatus> {
  if (IS_MOCK) return { streak: 3, available: true, today_day: 4, reward_cr: 400 };
  return get<StreakStatus>('/rewards/streak', initDataHeader());
}

export async function claimStreak(): Promise<StreakClaimResult> {
  if (IS_MOCK) return { streak: 4, reward_cr: 400 };
  return post<StreakClaimResult>('/rewards/streak', {}, initDataHeader());
}

// ---------- SHOWCASE (витрина профиля) ----------

export interface PlayerInventoryItem {
  id: string;
  name: string;
  rarity: string;
  condition: string;
}

export interface PlayerProfile {
  user_id: string;
  is_premium?: boolean;
  username: string;
  level: number;
  xp: number;
  xp_to_next: number;
  rep: number;
  cr: number;
  hours_in_game: number;
  member_since: string;
  showcase: { name: string; rarity: string } | null;
  showcase_items?: { name: string; rarity: string }[];
  inventory: PlayerInventoryItem[];
}

export interface PlayerSearchEntry {
  user_id: string;
  username: string | null;
  first_name: string | null;
  level: number;
  cr: number;
  is_premium: boolean;
}

/** Поиск игроков по нику или ID (для просмотра профилей и обменов). */
export async function searchPlayers(q = ''): Promise<PlayerSearchEntry[]> {
  return get<PlayerSearchEntry[]>(`/players?q=${encodeURIComponent(q)}`);
}

/** Публичный профиль игрока (виден из топа и поиска). */
export async function getPlayer(username: string): Promise<PlayerProfile> {
  return get<PlayerProfile>(`/players/${encodeURIComponent(username)}`);
}

/** Своя витрина (до 3 предметов). */
export async function getOwnShowcase(): Promise<{
  showcase: { name: string; rarity: string } | null;
  showcase_items?: { name: string; rarity: string }[];
}> {
  return get('/profile/showcase', initDataHeader());
}

/** Поставить/добавить/убрать предмет на витрину. */
export async function setShowcase(
  instanceId: string | null,
  action: 'set' | 'add' | 'remove' = 'set',
): Promise<void> {
  return post<void>('/profile/showcase', { instance_id: instanceId, action }, initDataHeader());
}

/** Поставить или снять замок с предмета в инвентаре. */
export async function toggleItemLock(instanceId: string): Promise<{ instance_id: string; is_locked: boolean }> {
  return post(`/inventory/${instanceId}/lock`, {}, initDataHeader());
}

// ---------- SMELT (переплавка дубликатов) ----------

export interface SmeltResult {
  item_name: string;
  bonus_cr: number;
  balance_after: number;
}

/** Сплавить два одинаковых предмета: остаётся один + CR-бонус по редкости. */
export async function smeltDuplicates(instanceAId: string, instanceBId: string): Promise<SmeltResult> {
  return post<SmeltResult>(
    '/inventory/smelt',
    { instance_a_id: instanceAId, instance_b_id: instanceBId },
    initDataHeader(),
  );
}

export interface AchievementClaimResult {
  tier: number;
  cr: number;
  xp: number;
}

/** Забрать награду за достижение (сервер проверяет ступень и повтор). */
export async function claimAchievement(achievementId: string, userId: string): Promise<AchievementClaimResult> {
  if (IS_MOCK) return { tier: 1, cr: 100, xp: 10 };
  return post<AchievementClaimResult>(`/achievements/${achievementId}/claim`, { user_id: userId }, initDataHeader());
}

// ---------- PREMIUM ----------

export interface PremiumStatus {
  active: boolean;
  lifetime: boolean;
  until: string | null;
}

/** Свой статус Premium (личность из подписанной сессии). */
export async function getPremiumStatus(): Promise<PremiumStatus> {
  if (IS_MOCK) return { active: false, lifetime: false, until: null };
  return get<PremiumStatus>('/premium/status', initDataHeader());
}

/** Создать счёт Telegram Stars для добровольной поддержки проекта. */
export async function createSupportInvoice(stars: number): Promise<{ invoice_link: string }> {
  if (IS_MOCK) return { invoice_link: '' };
  return post<{ invoice_link: string }>('/support/invoice', { stars }, initDataHeader());
}

// ---------- ПРОМОКОДЫ И РОЗЫГРЫШИ ----------

export interface ChannelInfo {
  channel_id: string;
  channel_link: string;
}

export interface RedeemPromoResult {
  code: string;
  reward_type: 'cr' | 'stars_discount';
  amount_cr: number;
  discount_pct: number;
  message: string;
}

export interface ActiveStarsDiscount {
  redemption_id: string | null;
  code: string | null;
  discount_pct: number;
}

export interface GiveawayPublic {
  id: string;
  title: string;
  description: string;
  prize_type: 'cr' | 'item' | 'premium_month';
  prize_cr: number;
  prize_item_id: string | null;
  prize_item_name: string | null;
  winners_count: number;
  participants_count: number;
  ends_at: string;
  require_channel_sub: boolean;
  status: 'active' | 'finished' | 'cancelled';
  created_at: string;
  finished_at: string | null;
  joined: boolean;
  is_winner: boolean;
  winners: string[];
}

export async function getChannelInfo(): Promise<ChannelInfo> {
  if (IS_MOCK) return { channel_id: '', channel_link: '' };
  return get<ChannelInfo>('/channel');
}

export async function redeemPromo(code: string): Promise<RedeemPromoResult> {
  return post<RedeemPromoResult>('/promos/redeem', { code }, initDataHeader());
}

export async function getMyStarsDiscount(): Promise<ActiveStarsDiscount> {
  if (IS_MOCK) return { redemption_id: null, code: null, discount_pct: 0 };
  return get<ActiveStarsDiscount>('/promos/my-discount', initDataHeader());
}

export async function getGiveaways(): Promise<GiveawayPublic[]> {
  if (IS_MOCK) return [];
  return get<GiveawayPublic[]>('/giveaways', initDataHeader());
}

export async function joinGiveaway(id: string): Promise<{ joined: boolean; already: boolean; participants_count: number }> {
  return post(`/giveaways/${id}/join`, {}, initDataHeader());
}

// ---------- АДМИН-ПАНЕЛЬ (строго по числовому telegram_id на сервере) ----------

export interface AdminStats {
  users_total: number;
  users_active_24h: number;
  total_cr: number;
  items_instances_total: number;
  active_listings: number;
  open_bug_reports: number;
  active_promos: number;
  active_giveaways: number;
  channel_id: string;
  channel_link: string;
}

export interface AdminUserRow {
  id: string;
  telegram_id: number;
  username: string | null;
  first_name: string | null;
  cr: number;
  level: number;
  is_premium: boolean;
  is_banned: boolean;
  ban_reason: string | null;
  created_at: string;
}

export interface AdminPromoRow {
  id: string;
  code: string;
  reward_type: 'cr' | 'stars_discount';
  amount_cr: number;
  discount_pct: number;
  max_uses: number;
  uses_count: number;
  require_channel_sub: boolean;
  expires_at: string | null;
  is_active: boolean;
  created_by_telegram_id: number;
  created_at: string;
}

export interface AdminBugReport {
  id: string;
  user_id: string;
  telegram_id: number;
  username: string | null;
  description: string;
  status: string;
  reward_cr: number;
  created_at: string;
}

export async function adminGetStats(): Promise<AdminStats> {
  return get<AdminStats>('/admin/stats', initDataHeader());
}

export async function adminUpdateChannel(channel_id: string, channel_link: string): Promise<ChannelInfo> {
  return post<ChannelInfo>('/admin/settings/channel', { channel_id, channel_link }, initDataHeader());
}

export async function adminListUsers(q = ''): Promise<AdminUserRow[]> {
  return get<AdminUserRow[]>(`/admin/users?q=${encodeURIComponent(q)}`, initDataHeader());
}

export async function adminAdjustBalance(userId: string, amount: number, reason: string): Promise<{ user_id: string; cr: number }> {
  return post(`/admin/users/${userId}/balance`, { amount, reason }, initDataHeader());
}

export async function adminGiveItem(userId: string, item_id: string): Promise<{ instance_id: string; item_name: string }> {
  return post(`/admin/users/${userId}/give-item`, { item_id }, initDataHeader());
}

export async function adminBanUser(userId: string, banned: boolean, reason?: string): Promise<{ user_id: string; is_banned: boolean }> {
  return post(`/admin/users/${userId}/ban`, { banned, reason }, initDataHeader());
}

export async function adminListPromos(): Promise<AdminPromoRow[]> {
  return get<AdminPromoRow[]>('/admin/promos', initDataHeader());
}

export async function adminCreatePromo(data: {
  code: string;
  reward_type: 'cr' | 'stars_discount';
  amount_cr?: number;
  discount_pct?: number;
  max_uses: number;
  ttl_hours?: number | null;
  require_channel_sub: boolean;
  publish_to_channel?: boolean;
}): Promise<AdminPromoRow> {
  return post<AdminPromoRow>('/admin/promos', data, initDataHeader());
}

export async function adminPublishPromo(id: string): Promise<{ published: boolean }> {
  return post(`/admin/promos/${id}/publish`, {}, initDataHeader());
}

export async function adminTogglePromo(id: string): Promise<AdminPromoRow> {
  return post<AdminPromoRow>(`/admin/promos/${id}/toggle`, {}, initDataHeader());
}

export async function adminListGiveaways(): Promise<GiveawayPublic[]> {
  return get<GiveawayPublic[]>('/admin/giveaways', initDataHeader());
}

export async function adminCreateGiveaway(data: {
  title: string;
  description: string;
  prize_type: 'cr' | 'item' | 'premium_month';
  prize_cr?: number;
  prize_item_id?: string | null;
  winners_count: number;
  duration_hours: number;
  require_channel_sub: boolean;
  publish_to_channel?: boolean;
}): Promise<GiveawayPublic> {
  return post<GiveawayPublic>('/admin/giveaways', data, initDataHeader());
}

export async function adminPublishGiveaway(id: string): Promise<{ published: boolean }> {
  return post(`/admin/giveaways/${id}/publish`, {}, initDataHeader());
}

export async function adminFinishGiveaway(id: string): Promise<{ status: string; winners: string[] }> {
  return post(`/admin/giveaways/${id}/finish`, {}, initDataHeader());
}

export async function adminCancelGiveaway(id: string): Promise<{ status: string }> {
  return post(`/admin/giveaways/${id}/cancel`, {}, initDataHeader());
}

export async function adminListBugReports(): Promise<AdminBugReport[]> {
  return get<AdminBugReport[]>('/admin/bug-reports', initDataHeader());
}

export async function adminRewardBugReport(report_id: string, reward_cr: number): Promise<{ status: string; reward_cr: number }> {
  return post('/admin/feedback/reward', { report_id, reward_cr }, initDataHeader());
}

export async function adminRejectBugReport(report_id: string): Promise<{ status: string }> {
  return post('/admin/feedback/reject', { report_id }, initDataHeader());
}

// ---------- РАССЫЛКА И ЛОГИ ОШИБОК ----------

export interface BroadcastResult {
  total: number;
  sent: number;
  failed: number;
  test_only: boolean;
}

export interface ErrorLogRow {
  id: string;
  source: string;
  level: string;
  endpoint: string;
  status_code: number | null;
  message: string;
  details: string;
  telegram_id: number | null;
  created_at: string;
}

export async function adminBroadcast(data: {
  text: string;
  include_app_button: boolean;
  test_only: boolean;
}): Promise<BroadcastResult> {
  return post<BroadcastResult>('/admin/broadcast', data, initDataHeader());
}

export async function adminListLogs(source = '', minStatus?: number): Promise<ErrorLogRow[]> {
  const params = new URLSearchParams();
  if (source) params.set('source', source);
  if (minStatus != null) params.set('min_status', String(minStatus));
  const qs = params.toString();
  return get<ErrorLogRow[]>(`/admin/logs${qs ? `?${qs}` : ''}`, initDataHeader());
}

export async function adminClearLogs(): Promise<{ deleted: number }> {
  return post<{ deleted: number }>('/admin/logs/clear', {}, initDataHeader());
}

export interface TransactionRow {
  id: string;
  type: string;
  amount: number;
  balance_after: number;
  reference_type?: string | null;
  description?: string | null;
  created_at: string;
}

export async function getTransactions(limit = 40): Promise<TransactionRow[]> {
  if (IS_MOCK) return [];
  return get<TransactionRow[]>(`/balances/transactions?limit=${limit}`, initDataHeader());
}

export interface SellBusinessResult {
  business_id: string;
  refund_cr: number;
  balance_after: number;
}

export async function sellBusiness(businessId: string): Promise<SellBusinessResult> {
  return post<SellBusinessResult>(`/businesses/${businessId}/sell`, {}, initDataHeader());
}

export interface CraftResult {
  item_instance_id: string;
  item_name: string;
  rarity: string;
  cost_cr: number;
  balance_after: number;
}

export async function craftItems(instanceIds: string[]): Promise<CraftResult> {
  return post<CraftResult>('/inventory/craft', { instance_ids: instanceIds }, initDataHeader());
}

export interface AuctionPublic {
  id: string;
  seller_id: string;
  seller_username?: string | null;
  item_instance_id: string;
  item_name: string;
  item_rarity: string;
  item_base_price: number;
  start_price: number;
  min_step: number;
  current_bid: number;
  highest_bidder_id?: string | null;
  highest_bidder_name?: string | null;
  bids_count: number;
  status: string;
  ends_at: string;
  created_at: string;
}

export async function getAuctions(): Promise<AuctionPublic[]> {
  if (IS_MOCK) return [];
  return get<AuctionPublic[]>('/auctions');
}

export async function createAuction(data: {
  item_instance_id: string;
  start_price: number;
  min_step: number;
  duration_hours: number;
  announce_channel: boolean;
}): Promise<AuctionPublic> {
  return post<AuctionPublic>('/auctions', data, initDataHeader());
}

export async function bidAuction(auctionId: string, amount: number): Promise<AuctionPublic> {
  return post<AuctionPublic>(`/auctions/${auctionId}/bid`, { amount }, initDataHeader());
}

export async function cancelAuction(auctionId: string): Promise<{ ok: boolean }> {
  return post<{ ok: boolean }>(`/auctions/${auctionId}/cancel`, {}, initDataHeader());
}

// ---------- МИНИ-ИГРЫ ----------

export type MinigameId = 'jump' | 'tower' | 'catcher';

export interface MinigameLeaderRow {
  game: MinigameId;
  username: string;
  best_score: number;
}

export interface GamesSummary {
  daily_earned_cr: number;
  daily_cap_cr: number;
  best_scores: { game: string; best_score: number }[];
  leaderboard: MinigameLeaderRow[];
}

export async function getGamesSummary(): Promise<GamesSummary> {
  if (IS_MOCK) return { daily_earned_cr: 0, daily_cap_cr: 1500, best_scores: [], leaderboard: [] };
  return get<GamesSummary>('/games/summary', initDataHeader());
}

export async function startMinigame(game: MinigameId): Promise<{ run_id: string; daily_earned_cr: number; daily_cap_cr: number }> {
  if (IS_MOCK) return { run_id: `mg-${Date.now()}`, daily_earned_cr: 0, daily_cap_cr: 1500 };
  return post('/games/start', { game }, initDataHeader());
}

export async function finishMinigame(runId: string, score: number): Promise<{
  score: number;
  reward_cr: number;
  daily_earned_cr: number;
  daily_cap_cr: number;
  best_score: number;
  balance_after: number;
}> {
  if (IS_MOCK) return { score, reward_cr: 0, daily_earned_cr: 0, daily_cap_cr: 1500, best_score: score, balance_after: 0 };
  return post('/games/finish', { run_id: runId, score }, initDataHeader());
}

// ---------- КЕЙСЫ И КЛЮЧИ ----------

export interface CaseDef {
  id: string;
  code: string;
  name: string;
  description: string;
  price_cr: number;
  key_cost: number;
  min_rarity: string;
}

export interface CaseOpeningRow {
  id: string;
  case_code: string;
  item_name: string;
  rarity: string;
  used_key: boolean;
  created_at: string;
}

export interface CasesOverview {
  keys: number;
  key_price_cr: number;
  cases: CaseDef[];
  recent: CaseOpeningRow[];
}

export interface OpenCaseResult {
  item_instance_id: string;
  item_id: string;
  item_name: string;
  rarity: string;
  is_limited: boolean;
  used_key: boolean;
  keys_after: number;
  balance_after: number;
}

export async function getCases(): Promise<CasesOverview> {
  return get<CasesOverview>('/cases', initDataHeader());
}

export async function buyCaseKey(count = 1): Promise<{ keys: number; balance_after: number }> {
  return post('/cases/buy-key', { count }, initDataHeader());
}

export async function openCase(code: string, useKey: boolean): Promise<OpenCaseResult> {
  return post(`/cases/${encodeURIComponent(code)}/open`, { use_key: useKey }, initDataHeader());
}

// ---------- КОНТРАКТЫ NPC ----------

export interface ContractView {
  id: string;
  npc_name: string;
  title: string;
  description: string;
  required_item_id: string;
  required_item_name: string;
  required_item_rarity: string;
  required_qty: number;
  owned_qty: number;
  reward_cr: number;
  reward_xp: number;
  reward_keys: number;
  expires_at: string;
  completed: boolean;
}

export async function getContracts(): Promise<ContractView[]> {
  return get<ContractView[]>('/contracts', initDataHeader());
}

export async function fulfillContract(id: string): Promise<{
  reward_cr: number;
  reward_xp: number;
  reward_keys: number;
  balance_after: number;
  keys_after: number;
}> {
  return post(`/contracts/${id}/fulfill`, {}, initDataHeader());
}

// ---------- КЛАНЫ ----------

export interface ClanSummary {
  id: string;
  name: string;
  tag: string;
  description: string;
  level: number;
  bank_cr: number;
  members_count: number;
  member_limit: number;
}

export interface MyClanDetails {
  id: string;
  name: string;
  tag: string;
  description: string;
  level: number;
  bank_cr: number;
  member_limit: number;
  upgrade_cost_cr: number;
  my_role: string;
  members: { user_id: string; username: string | null; role: string; contributed_cr: number }[];
}

export interface ClansOverview {
  create_cost_cr: number;
  my_clan: MyClanDetails | null;
  leaderboard: ClanSummary[];
}

export async function getClans(): Promise<ClansOverview> {
  return get<ClansOverview>('/clans', initDataHeader());
}

export async function createClan(name: string, tag: string, description: string): Promise<{ ok: boolean; balance_after?: number }> {
  return post('/clans', { name, tag, description }, initDataHeader());
}

export async function joinClan(id: string): Promise<{ ok: boolean }> {
  return post(`/clans/${id}/join`, {}, initDataHeader());
}

export async function leaveClan(): Promise<{ ok: boolean }> {
  return post('/clans/leave', {}, initDataHeader());
}

export async function donateClan(amount: number): Promise<{ ok: boolean; bank_cr: number; balance_after?: number }> {
  return post('/clans/donate', { amount }, initDataHeader());
}

export async function upgradeClan(): Promise<{ ok: boolean; level: number }> {
  return post('/clans/upgrade', {}, initDataHeader());
}

// ---------- ТЕХНИЧЕСКАЯ ИНФОРМАЦИЯ ----------

export interface LangStat {
  name: string;
  bytes: number;
  pct: number;
  color: string;
}

export interface TechInfoResponse {
  github_url: string;
  languages: LangStat[];
  total_code_bytes: number;
  stats: {
    players: number;
    online_now: number;
    catalog_items: number;
    items_in_circulation: number;
    transactions_total: number;
    migrations_applied: number;
    uptime_hours: number;
  };
}

export async function getTechInfo(): Promise<TechInfoResponse> {
  return get<TechInfoResponse>('/tech');
}

export function reportClientError(endpoint: string, message: string, details = ''): void {
  if (IS_MOCK) return;
  let telegram_id: number | undefined;
  try {
    const raw = localStorage.getItem('mercant_user');
    if (raw) telegram_id = (JSON.parse(raw) as { telegram_id?: number }).telegram_id;
  } catch {
    // ignore
  }
  fetch(`${API_BASE_URL}/errors/client`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ endpoint, message, details, telegram_id }),
  }).catch(() => {});
}
