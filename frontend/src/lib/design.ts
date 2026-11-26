/// Дизайн-токены MERCANT.
/// Разработано с использованием навыка frontend-design.
/// Стиль: Minimal, тёмная тема по умолчанию, чернильный фон с золотым акцентом экономики.

export const colors = {
  // Базовые
  ink: '#0B1120',           // Базовый фон (чернильный)
  surface: '#161E2E',       // Панели, карточки
  surfaceElevated: '#1F2A3F', // Выпадающие списки, активные состояния
  
  // Акцент экономики
  gold: '#C5A059',          // Акцент (CR, ценники, важные кнопки)
  goldSoft: '#E8DCC8',      // Мягкий вариант акцента
  
  // Текст
  textPrimary: '#E2E8F0',   // Основной текст
  textSecondary: '#94A3B8', // Вспомогательный текст
  textMuted: '#64748B',     // Второстепенная информация, disabled
  
  // Разделители
  border: '#334155',        // Разделители, обводки
  
  // Семантические
  success: '#10B981',       // Успех, прибыль
  danger: '#F43F5E',        // Ошибка, убыток
  warning: '#F59E0B',       // Предупреждение
  
  // Редкости предметов
  rarityCommon: '#94A3B8',
  rarityUncommon: '#34D399',
  rarityRare: '#60A5FA',
  rarityEpic: '#A855F7',
  rarityLegendary: '#F59E0B',
} as const;

export const spacing = {
  xs: 4,
  sm: 8,
  md: 12,
  lg: 16,
  xl: 20,
  xxl: 24,
  xxxl: 32,
  huge: 48,
  giant: 64,
} as const;

export const radius = {
  sm: 4,
  md: 8,
  lg: 12,
} as const;

export const typography = {
  // Размеры шрифта
  textXs: '12px',
  textSm: '14px',
  textMd: '16px',
  textLg: '20px',
  textXl: '28px',
  text2xl: '32px',
  
  // Жирность
  fontRegular: 400,
  fontMedium: 500,
  fontSemiBold: 600,
  
  // Семейство
  fontFamily: 'Inter, system-ui, -apple-system, sans-serif',
} as const;

export const breakpoints = {
  sm: '640px',
  md: '768px',
  lg: '1024px',
  xl: '1280px',
} as const;

export const zIndex = {
  dropdown: 100,
  modal: 200,
  toast: 300,
} as const;
