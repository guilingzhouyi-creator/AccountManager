/**
 * Module: Selection & Range Calculation Helpers
 * File Path: src/utils/selection.ts
 * Architecture Role: Presentation Layer Utilities for Selection & Multi-select
 * Responsibilities:
 *   1. Compute inverted selection set for a given list of visible item IDs.
 *   2. Compute index slices for Shift-click contiguous range multi-selection.
 */

/**
 * Computes the inverted selection set against the current visible item IDs.
 *
 * @param currentSelected - Set of currently selected IDs.
 * @param visibleIds - Array of currently visible/filtered item IDs.
 * @returns New Set with selection state flipped for all visible IDs.
 */
export function computeInvertedSelection(
  currentSelected: Set<string>,
  visibleIds: string[]
): Set<string> {
  const next = new Set(currentSelected);
  for (const id of visibleIds) {
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
  }
  return next;
}

/**
 * Computes contiguous IDs slice for Shift-click range selection.
 *
 * @param allIds - Ordered array of all visible item IDs.
 * @param lastIndex - Index of the previous click anchor, or null if first click.
 * @param currentIndex - Index of the target click item.
 * @returns Object with rangeIds array and updated anchor index.
 */
export function computeRangeSelection(
  allIds: string[],
  lastIndex: number | null,
  currentIndex: number
): { rangeIds: string[]; newLastIndex: number } {
  if (currentIndex < 0 || currentIndex >= allIds.length) {
    return { rangeIds: [], newLastIndex: lastIndex ?? 0 };
  }

  if (lastIndex === null || lastIndex === currentIndex) {
    return {
      rangeIds: [allIds[currentIndex]],
      newLastIndex: currentIndex,
    };
  }

  const start = Math.max(0, Math.min(lastIndex, currentIndex));
  const end = Math.min(allIds.length - 1, Math.max(lastIndex, currentIndex));
  return {
    rangeIds: allIds.slice(start, end + 1),
    newLastIndex: currentIndex,
  };
}

/**
 * Removes stale IDs from selection that no longer exist in the current account list.
 *
 * @param selectedIds - Current set of selected IDs.
 * @param validIds - Valid account IDs currently loaded in the vault.
 * @returns Filtered Set preserving only IDs present in validIds.
 */
export function pruneSelectedIds(
  selectedIds: Set<string>,
  validIds: string[]
): Set<string> {
  if (selectedIds.size === 0) return new Set();
  const validSet = new Set(validIds);
  const next = new Set<string>();
  for (const id of selectedIds) {
    if (validSet.has(id)) {
      next.add(id);
    }
  }
  return next;
}

/**
 * Counts how many selected IDs are currently hidden outside the filtered visible list.
 *
 * @param selectedIds - Current set of selected IDs.
 * @param visibleIds - Array of currently visible/filtered item IDs.
 * @returns Number of selected items not visible in current filter.
 */
export function countHiddenSelected(
  selectedIds: Set<string>,
  visibleIds: string[]
): number {
  if (selectedIds.size === 0) return 0;
  const visibleSet = new Set(visibleIds);
  let hidden = 0;
  for (const id of selectedIds) {
    if (!visibleSet.has(id)) {
      hidden++;
    }
  }
  return hidden;
}
