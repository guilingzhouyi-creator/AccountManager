/**
 * Module: Account Natural Sort & Group Ordering Engine
 * File Path: src/utils/sort.ts
 * Architecture Role: Presentation Utility & Account Collection Ordering
 * Dependencies & Triggers:
 *   - Consumed by `AccountTable.vue` and `AccountCard.vue` to dynamically sort account lists.
 *   - Uses native `Intl.Collator` for locale-sensitive natural collation.
 * Responsibilities:
 *   - Implement multi-mode sorting (group clustering, natural alphanumeric, timestamp, status).
 *   - Ensure stable sorting of numerical sequences inside strings
 *     (e.g. "Account 2" before "Account 10").
 *   - Group accounts by custom tags with ungrouped items placed deterministically at the end.
 * Exit Semantics & Design Rationale:
 *   - Pure deterministic function: returns a new sorted array without mutating input slice.
 *   - Human-Recoverable Operations Protocol:
 *     - Undefined Properties: Falls back to email or record id comparison if name is blank.
 *   - Agent Quick Reference:
 *     - Primary exports: `sortAccounts()`, `naturalCompare()`, `SORT_OPTIONS`
 */

import type { AccountEntity, SortMode } from '../types';

export type { SortMode };

/**
 * Sort selector option metadata including value, human-readable label, and UI icon.
 */
export interface SortOption {
  value: SortMode;
  label: string;
  icon: string;
}

/**
 * Predefined sorting mode options for UI selectors.
 */
export const SORT_OPTIONS: SortOption[] = [
  { value: 'group', label: '分组优先 (邻近聚类 + 序号)', icon: '🏷️' },
  { value: 'name_asc', label: '名称序号 (1 → 9 / A → Z)', icon: '🔤' },
  { value: 'name_desc', label: '名称序号 (9 → 1 / Z → A)', icon: '🔤' },
  { value: 'email_asc', label: '账号邮箱 (A → Z)', icon: '📧' },
  { value: 'email_desc', label: '账号邮箱 (Z → A)', icon: '📧' },
  { value: 'time_desc', label: '录入时间 (最新在前)', icon: '🕒' },
  { value: 'time_asc', label: '录入时间 (最早在前)', icon: '🕒' },
  { value: 'status', label: '使用状态 (使用中优先)', icon: '🟢' },
  { value: 'oauth_unauth_first', label: 'OAuth 认证 (待认证优先置顶)', icon: '⚪' },
];

const collator = new Intl.Collator('zh-CN', {
  numeric: true,
  sensitivity: 'base',
});

/**
 * Natural alphanumeric string comparison supporting CJK and embedded numbers.
 */
export function naturalCompare(a: string = '', b: string = ''): number {
  const normA = (a ?? '').trim();
  const normB = (b ?? '').trim();
  return collator.compare(normA, normB);
}

function parseAccountTimestamp(created_at?: string | number): number {
  if (typeof created_at === 'number') {
    return created_at;
  }
  const parsed = Number(new Date(created_at || 0));
  return isNaN(parsed) ? 0 : parsed;
}

function sortByGroup(a: AccountEntity, b: AccountEntity): number {
  const gA = (a.group || '').trim();
  const gB = (b.group || '').trim();

  // 1. 有明确自定义分组的账号排在前面，未分组统一排在末尾
  if (gA && !gB) return -1;
  if (!gA && gB) return 1;

  // 2. 同为有分组账号时，按分组名称聚类
  if (gA !== gB) {
    return naturalCompare(gA, gB);
  }

  // 3. 同一分组内：按名称/别名自然序号排序，若无别名则按邮箱序号
  const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
  const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
  const nameCmp = naturalCompare(nameA, nameB);
  if (nameCmp !== 0) return nameCmp;

  return naturalCompare(a.account_email, b.account_email);
}

function sortByNameAsc(a: AccountEntity, b: AccountEntity): number {
  const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
  const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
  const cmp = naturalCompare(nameA, nameB);
  return cmp !== 0 ? cmp : naturalCompare(a.account_email, b.account_email);
}

function sortByNameDesc(a: AccountEntity, b: AccountEntity): number {
  const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
  const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
  const cmp = naturalCompare(nameB, nameA);
  return cmp !== 0 ? cmp : naturalCompare(b.account_email, a.account_email);
}

function sortByTimeDesc(a: AccountEntity, b: AccountEntity): number {
  const timeA = parseAccountTimestamp(a.created_at);
  const timeB = parseAccountTimestamp(b.created_at);
  if (timeA !== timeB) {
    return timeB - timeA;
  }
  return String(b.id || '').localeCompare(String(a.id || ''));
}

function sortByTimeAsc(a: AccountEntity, b: AccountEntity): number {
  const timeA = parseAccountTimestamp(a.created_at);
  const timeB = parseAccountTimestamp(b.created_at);
  if (timeA !== timeB) {
    return timeA - timeB;
  }
  return String(a.id || '').localeCompare(String(b.id || ''));
}

function sortByStatus(a: AccountEntity, b: AccountEntity): number {
  const deactA = a.deactivated_date ? 1 : 0;
  const deactB = b.deactivated_date ? 1 : 0;
  if (deactA !== deactB) return deactA - deactB;

  const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
  const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
  return naturalCompare(nameA, nameB);
}

function sortByOAuthUnauth(a: AccountEntity, b: AccountEntity): number {
  const aAuth = a.oauth_authorized ? 1 : 0;
  const bAuth = b.oauth_authorized ? 1 : 0;
  if (aAuth !== bAuth) {
    return aAuth - bAuth; // 0 (待认证) 排在 1 (已认证) 之前
  }
  return sortByGroup(a, b);
}

/**
 * Sort account array based on chosen sort criteria mode.
 */
export function sortAccounts(accounts: AccountEntity[], mode: SortMode): AccountEntity[] {
  const list = [...accounts];

  switch (mode) {
    case 'group':
      return list.sort(sortByGroup);
    case 'name_asc':
      return list.sort(sortByNameAsc);
    case 'name_desc':
      return list.sort(sortByNameDesc);
    case 'email_asc':
      return list.sort((a, b) => naturalCompare(a.account_email, b.account_email));
    case 'email_desc':
      return list.sort((a, b) => naturalCompare(b.account_email, a.account_email));
    case 'time_desc':
      return list.sort(sortByTimeDesc);
    case 'time_asc':
      return list.sort(sortByTimeAsc);
    case 'status':
      return list.sort(sortByStatus);
    case 'oauth_unauth_first':
      return list.sort(sortByOAuthUnauth);
    default:
      return list;
  }
}
