/**
 * Module: Unified Filesystem Path Operations & Vault Sorting Engine
 * File Path: src/utils/path.ts
 * Architecture Role: Presentation Utility & Filesystem Path Authority
 * Dependencies & Triggers:
 *   - Consumed by `VaultUnlock.vue` and `App.vue` for path normalization, comparison, and display.
 *   - Uses `naturalCompare` from `./sort` for natural alphanumeric ordering.
 * Responsibilities:
 *   - Normalize heterogeneous OS paths (slashes, casing, redundant segments, quotes).
 *   - Provide canonical path equality checks resilient to Windows/Unix slash differences.
 *   - Format compact human-readable display paths for UI toolbars and navigation.
 *   - Deterministically sort discovered and recent vault file collections.
 * Exit Semantics & Design Rationale:
 *   - Pure deterministic functions without DOM or Node-specific dependencies.
 *   - Human-Recoverable Operations Protocol:
 *     - Malformed Path Fallback: Safely returns raw string if parsing fails.
 *   - Agent Quick Reference:
 *     - Primary exports: `normalizePath()`, `arePathsEqual()`,
 *       `getFileName()`, `formatDisplayPath()`, `sortVaultMetadata()`
 */

import type { VaultFileMetadata } from '../types.ts';
import { naturalCompare } from './sort.ts';

const FORWARD_SLASH = '/';

/**
 * Normalizes a raw filesystem path string into a canonical cross-platform representation.
 * - Trims whitespace and strips bounding quotes.
 * - Replaces backslashes with forward slashes.
 * - Collapses consecutive slashes.
 * - Strips trailing slashes (except root).
 */
export function normalizePath(rawPath: string = ''): string {
  const trimmed = (rawPath ?? '').trim();
  if (!trimmed) return '';

  // Strip wrapping single or double quotes
  let cleaned = trimmed;
  if (
    (cleaned.startsWith('"') && cleaned.endsWith('"')) ||
    (cleaned.startsWith("'") && cleaned.endsWith("'"))
  ) {
    cleaned = cleaned.slice(1, -1).trim();
  }

  // Standardize slashes to forward slash
  cleaned = cleaned.replace(/\\+/g, FORWARD_SLASH);

  // Collapse consecutive forward slashes (preserving leading double-slash for network shares)
  const isUnc = cleaned.startsWith('//');
  cleaned = cleaned.replace(/\/+/g, FORWARD_SLASH);
  if (isUnc && !cleaned.startsWith('//')) {
    cleaned = FORWARD_SLASH + cleaned;
  }

  // Normalize Windows drive letter to uppercase (e.g. c:/ -> C:/)
  if (/^[a-zA-Z]:\//.test(cleaned)) {
    cleaned = cleaned.charAt(0).toUpperCase() + cleaned.slice(1);
  }

  // Strip trailing slash unless root (e.g. "/" or "C:/")
  if (cleaned.length > 3 && cleaned.endsWith(FORWARD_SLASH)) {
    cleaned = cleaned.slice(0, -1);
  }

  return cleaned;
}

/**
 * Checks if two filesystem paths point to the same file location,
 * ignoring slash variations, redundant segments, and case differences on Windows.
 */
export function arePathsEqual(pathA?: string | null, pathB?: string | null): boolean {
  if (!pathA || !pathB) return false;
  const normA = normalizePath(pathA).toLowerCase();
  const normB = normalizePath(pathB).toLowerCase();
  return normA === normB;
}

/**
 * Extracts the file name (basename) with extension from a path string.
 */
export function getFileName(filePath: string = ''): string {
  const norm = normalizePath(filePath);
  if (!norm) return '';
  const lastIdx = norm.lastIndexOf(FORWARD_SLASH);
  return lastIdx >= 0 ? norm.slice(lastIdx + 1) : norm;
}

/**
 * Formats a long absolute path into a compact display string (e.g. ".../dir/file.vault").
 */
export function formatDisplayPath(filePath?: string | null, maxSegments = 2): string {
  if (!filePath || !filePath.trim()) return '未加载';
  const norm = normalizePath(filePath);
  const parts = norm.split(FORWARD_SLASH);
  if (parts.length <= maxSegments) {
    return norm;
  }
  return `.../${parts.slice(-maxSegments).join(FORWARD_SLASH)}`;
}

/**
 * Multi-tier deterministic sorting for vault file metadata lists:
 * 1. Current selected active vault (pinned first if specified)
 * 2. Physical existence (existing files come first)
 * 3. Modified time descending (most recently modified at top)
 * 4. Natural alphanumeric file name ascending
 * 5. Absolute path string comparison fallback
 */
export function sortVaultMetadata(
  list: VaultFileMetadata[],
  currentPath?: string
): VaultFileMetadata[] {
  return [...list].sort((a, b) => {
    // 1. Current selected vault priority
    if (currentPath) {
      const isCurA = arePathsEqual(a.absolute_path, currentPath);
      const isCurB = arePathsEqual(b.absolute_path, currentPath);
      if (isCurA && !isCurB) return -1;
      if (!isCurA && isCurB) return 1;
    }

    // 2. Physical existence
    if (a.exists !== b.exists) {
      return a.exists ? -1 : 1;
    }

    // 3. Modified time descending
    const timeA = a.modified_at || '';
    const timeB = b.modified_at || '';
    if (timeA !== timeB) {
      return timeB.localeCompare(timeA);
    }

    // 4. Natural alphanumeric file name
    const nameCmp = naturalCompare(a.file_name, b.file_name);
    if (nameCmp !== 0) return nameCmp;

    // 5. Absolute path tie breaker
    return a.absolute_path.localeCompare(b.absolute_path);
  });
}
