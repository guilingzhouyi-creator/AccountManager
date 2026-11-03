import type { GoogleAccount } from '../types';

export type SortMode =
  | 'group'
  | 'name_asc'
  | 'name_desc'
  | 'email_asc'
  | 'email_desc'
  | 'time_desc'
  | 'time_asc'
  | 'status';

export interface SortOption {
  value: SortMode;
  label: string;
  icon: string;
}

export const SORT_OPTIONS: SortOption[] = [
  { value: 'group', label: '分组优先 (邻近聚类 + 序号)', icon: '🏷️' },
  { value: 'name_asc', label: '名称序号 (1 → 9 / A → Z)', icon: '🔤' },
  { value: 'name_desc', label: '名称序号 (9 → 1 / Z → A)', icon: '🔤' },
  { value: 'email_asc', label: '账号邮箱 (A → Z)', icon: '📧' },
  { value: 'email_desc', label: '账号邮箱 (Z → A)', icon: '📧' },
  { value: 'time_desc', label: '录入时间 (最新在前)', icon: '🕒' },
  { value: 'time_asc', label: '录入时间 (最早在前)', icon: '🕒' },
  { value: 'status', label: '使用状态 (使用中优先)', icon: '🟢' },
];

const collator = new Intl.Collator('zh-CN', {
  numeric: true,
  sensitivity: 'base',
});

/**
 * 自然语言与序号比较（正确处理中文、英文字符串中的数字，如 "Jio号2" < "Jio号10"）
 */
export function naturalCompare(a: string = '', b: string = ''): number {
  return collator.compare(a, b);
}

/**
 * 核心账号排序算法
 */
export function sortAccounts(accounts: GoogleAccount[], mode: SortMode): GoogleAccount[] {
  const list = [...accounts];

  switch (mode) {
    case 'group':
      return list.sort((a, b) => {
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
      });

    case 'name_asc':
      return list.sort((a, b) => {
        const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
        const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
        const cmp = naturalCompare(nameA, nameB);
        return cmp !== 0 ? cmp : naturalCompare(a.account_email, b.account_email);
      });

    case 'name_desc':
      return list.sort((a, b) => {
        const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
        const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
        const cmp = naturalCompare(nameB, nameA);
        return cmp !== 0 ? cmp : naturalCompare(b.account_email, a.account_email);
      });

    case 'email_asc':
      return list.sort((a, b) => naturalCompare(a.account_email, b.account_email));

    case 'email_desc':
      return list.sort((a, b) => naturalCompare(b.account_email, a.account_email));

    case 'time_desc':
      // 最新创建在前
      return list.sort((a, b) => {
        const timeA = typeof a.created_at === 'number' ? a.created_at : Number(new Date(a.created_at || 0));
        const timeB = typeof b.created_at === 'number' ? b.created_at : Number(new Date(b.created_at || 0));
        if (timeA !== timeB && !isNaN(timeA) && !isNaN(timeB)) {
          return timeB - timeA;
        }
        return String(b.id || '').localeCompare(String(a.id || ''));
      });

    case 'time_asc':
      // 最早创建在前
      return list.sort((a, b) => {
        const timeA = typeof a.created_at === 'number' ? a.created_at : Number(new Date(a.created_at || 0));
        const timeB = typeof b.created_at === 'number' ? b.created_at : Number(new Date(b.created_at || 0));
        if (timeA !== timeB && !isNaN(timeA) && !isNaN(timeB)) {
          return timeA - timeB;
        }
        return String(a.id || '').localeCompare(String(b.id || ''));
      });

    case 'status':
      return list.sort((a, b) => {
        const deactA = a.deactivated_date ? 1 : 0;
        const deactB = b.deactivated_date ? 1 : 0;
        if (deactA !== deactB) return deactA - deactB; // 使用中 (0) 优先于已停用 (1)

        const nameA = a.account_name?.trim() || a.account_email?.trim() || '';
        const nameB = b.account_name?.trim() || b.account_email?.trim() || '';
        return naturalCompare(nameA, nameB);
      });

    default:
      return list;
  }
}
