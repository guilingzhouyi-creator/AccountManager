/**
 * Module: Group Helper & Alias Synthesizer
 * File Path: src/utils/group-helper.ts
 * Architecture Role: Domain Business Logic & Normalization Utility
 * Responsibilities:
 *   - Enforce unified group naming format `[名称]分组`.
 *   - Extract clean group prefix without trailing `分组` suffix.
 *   - Synthesize standardized account aliases (`前缀1`, `前缀2`, `前缀3`...).
 *   - Compute sequential next index for new and batch imported accounts in a group.
 *   - Provide pure deterministic batch rename mapping.
 */

import type { GoogleAccount } from '../types';

/**
 * Escapes characters with special meaning in regular expressions.
 */
function escapeRegex(str: string): string {
  return str.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * Standardize group name to `[名称]分组` format.
 * - Empty / whitespace-only / `未分组` / `__UNGROUPED__` strings normalize to `''` (ungrouped).
 * - Appends `分组` if missing.
 */
export function normalizeGroupName(name?: string | null): string {
  if (!name) return '';
  const trimmed = name.trim();
  if (!trimmed || trimmed === '未分组' || trimmed === '__UNGROUPED__') {
    return '';
  }
  if (trimmed.endsWith('分组')) {
    return trimmed;
  }
  return `${trimmed}分组`;
}

/**
 * Extract clean group prefix for alias generation.
 * - Strips trailing `分组` if present (e.g. `Google分组` -> `Google`).
 * - If the group name itself is `分组`, returns `分组`.
 * - If empty or ungrouped, defaults to fallback `账号`.
 */
export function extractGroupPrefix(groupName?: string | null): string {
  if (!groupName) return '账号';
  const trimmed = groupName.trim();
  if (!trimmed || trimmed === '未分组' || trimmed === '__UNGROUPED__') {
    return '账号';
  }
  if (trimmed.endsWith('分组')) {
    const prefix = trimmed.slice(0, -2).trim();
    return prefix || '分组';
  }
  return trimmed;
}

/**
 * Format alias by joining prefix and numeric index.
 * Example: `generateGroupAlias("Google", 1)` -> `"Google1"`.
 */
export function generateGroupAlias(prefix: string, index: number): string {
  const cleanPrefix = prefix.trim() || '账号';
  const cleanIndex = Math.max(1, Math.floor(index));
  return `${cleanPrefix}${cleanIndex}`;
}

/**
 * Compute the next available sequential index for an account entering target group.
 * - Inspects accounts currently matching target group.
 * - Extracts existing `${prefix}(\d+)` numeric suffixes to determine maximum index.
 * - Returns `maxIndex + 1` (minimum 1).
 */
export function getNextGroupIndex(
  accounts: Array<Pick<GoogleAccount, 'group' | 'account_name'>>,
  groupName?: string | null
): number {
  const normalizedTarget = normalizeGroupName(groupName);
  if (!normalizedTarget) return 1;

  const prefix = extractGroupPrefix(normalizedTarget);
  const regex = new RegExp(`^${escapeRegex(prefix)}[_\\-\\s]?(\\d+)$`, 'i');

  let maxIndex = 0;
  let matchingGroupCount = 0;

  for (const acc of accounts) {
    const accGroupNorm = normalizeGroupName(acc.group);
    if (accGroupNorm !== normalizedTarget) continue;

    matchingGroupCount++;
    const name = (acc.account_name || '').trim();
    const match = name.match(regex);
    if (!match || !match[1]) continue;

    const num = parseInt(match[1], 10);
    if (!isNaN(num) && num > maxIndex) {
      maxIndex = num;
    }
  }

  // If numbers were found, continue from maxIndex + 1.
  // Otherwise if accounts exist in the group without numeric aliases, return count + 1.
  if (maxIndex > 0) {
    return maxIndex + 1;
  }
  if (matchingGroupCount > 0) {
    return matchingGroupCount + 1;
  }
  return 1;
}

/**
 * Options for configuring batch account alias and group generation.
 */
export interface BatchRenameOption {
  /** When true, resets indexing to 1 instead of continuing from max existing index */
  startFromOne?: boolean;
  /** Custom alias prefix to use instead of extracting from group name */
  customPrefix?: string;
  /** Whether to simultaneously assign accounts to target group */
  assignGroup?: boolean;
}

/**
 * Calculated result item for a single account during batch renaming.
 */
export interface RenameResultItem {
  /** Account unique ID */
  id: string;
  /** Synthesized new alias (e.g. `Google1`) */
  newName: string;
  /** Normalized target group (e.g. `Google分组`) */
  newGroup: string;
}

/**
 * Tests whether an account alias matches the auto-generated `<prefix><digits>` format.
 * Safely escapes regex metacharacters in the prefix (e.g. `C++`, `VIP(1)`).
 */
export function isAutoGroupAlias(alias: string, prefix: string): boolean {
  const cleanAlias = (alias || '').trim();
  const cleanPrefix = (prefix || '').trim();
  if (!cleanAlias || !cleanPrefix) return false;
  const regex = new RegExp(`^${escapeRegex(cleanPrefix)}\\d+$`, 'i');
  return regex.test(cleanAlias);
}

/**
 * Creates a stateful sequential alias allocator across multiple target groups
 * for batch import flows so accounts in distinct groups advance independently.
 */
export function createGroupAliasAllocator(
  existingAccounts: Array<Pick<GoogleAccount, 'group' | 'account_name'>>
): (targetGroup: string) => string {
  const nextIndexMap = new Map<string, number>();

  return (targetGroup: string): string => {
    const normalized = normalizeGroupName(targetGroup);
    if (!normalized) return '';
    const prefix = extractGroupPrefix(normalized);
    let nextIdx = nextIndexMap.get(normalized);
    if (nextIdx === undefined) {
      nextIdx = getNextGroupIndex(existingAccounts, normalized);
    }
    nextIndexMap.set(normalized, nextIdx + 1);
    return generateGroupAlias(prefix, nextIdx);
  };
}

/**
 * Generate sequential aliases and group assignment for a batch of accounts.
 */
export function batchGenerateGroupAliases(
  accountsToRename: Array<Pick<GoogleAccount, 'id' | 'account_name' | 'group'>>,
  allAccounts: Array<Pick<GoogleAccount, 'id' | 'account_name' | 'group'>>,
  targetGroup: string,
  options?: BatchRenameOption
): RenameResultItem[] {
  const normalizedTarget = normalizeGroupName(targetGroup);
  const prefix = (options?.customPrefix && options.customPrefix.trim()) ||
    extractGroupPrefix(normalizedTarget);

  let startIndex = 1;
  if (!options?.startFromOne) {
    const renameIdSet = new Set(accountsToRename.map((a) => a.id).filter(Boolean));
    const retainedAccounts = allAccounts.filter((a) => !renameIdSet.has(a.id));
    startIndex = getNextGroupIndex(retainedAccounts, normalizedTarget);
  }

  return accountsToRename.map((acc, idx) => {
    const index = startIndex + idx;
    return {
      id: acc.id,
      newName: generateGroupAlias(prefix, index),
      newGroup: normalizedTarget,
    };
  });
}
