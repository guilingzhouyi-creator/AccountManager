/**
 * Global Constants & Application Defaults Central Hub
 * File: src/constants/index.ts
 */

/**
 * Millisecond conversion factors for time calculations.
 */
export const TIME_CONSTANTS = {
  MS_PER_SECOND: 1000,
  MS_PER_MINUTE: 1000 * 60,
  MS_PER_HOUR: 1000 * 60 * 60,
  MS_PER_DAY: 1000 * 60 * 60 * 24,
} as const;

/**
 * Calendar month and day boundary constraints for date parsing.
 */
export const DATE_BOUNDS = {
  MAX_MONTH: 12,
  MIN_MONTH: 1,
  MAX_DAY: 31,
  MIN_DAY: 1,
  PAD_ZERO: '0',
} as const;

/**
 * Text delimiters utilized across account credential parsing heuristics.
 */
export const DELIMITERS = {
  PIPE: '|',
  DASH: '---',
  COLON: ':',
  AT: '@',
} as const;

/**
 * Canonical account type identifiers and domain descriptors.
 */
export const ACCOUNT_TYPES = {
  GOOGLE: 'Google',
  CHATGPT: 'ChatGPT',
  GMAIL_DOMAIN: '@gmail.com',
} as const;

/**
 * Sorting algorithm parameters and priority weighting coefficients.
 */
export const SORT_CONSTANTS = {
  DEFAULT_MODE: 'group' as const,
  PINNED_PRIORITY_WEIGHT: 10000,
} as const;

/**
 * LocalStorage persistent state keys.
 */
export const STORAGE_KEYS = {
  VIEW_MODE: 'gam_view_mode',
  SORT_MODE: 'gam_sort_mode',
  WINDOW_GEOMETRY: 'gam_window_geometry',
} as const;
