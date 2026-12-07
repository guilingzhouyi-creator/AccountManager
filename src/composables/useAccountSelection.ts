/**
 * Module: Multi-Account Selection State & Range Operations Composable
 * File Path: src/composables/useAccountSelection.ts
 */

import { ref, computed } from 'vue';
import type { GoogleAccount } from '../types';
import {
  computeInvertedSelection,
  pruneSelectedIds,
  countHiddenSelected,
} from '../utils/selection';

export function useAccountSelection(getFilteredAccounts: () => GoogleAccount[]) {
  const selectedAccountIds = ref<Set<string>>(new Set());
  const selectionEpoch = ref(0);

  const hiddenSelectedCount = computed(() => {
    return countHiddenSelected(
      selectedAccountIds.value,
      getFilteredAccounts().map((a) => a.id)
    );
  });

  function handleToggleSelect(id: string) {
    const next = new Set(selectedAccountIds.value);
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selectedAccountIds.value = next;
  }

  function handleSelectRange(rangeIds: string[], willSelect: boolean) {
    const next = new Set(selectedAccountIds.value);
    for (const id of rangeIds) {
      if (willSelect) {
        next.add(id);
      } else {
        next.delete(id);
      }
    }
    selectedAccountIds.value = next;
  }

  function handleInvertSelection() {
    const currentFilteredIds = getFilteredAccounts().map((a) => a.id);
    selectedAccountIds.value = computeInvertedSelection(
      selectedAccountIds.value,
      currentFilteredIds
    );
    selectionEpoch.value += 1;
  }

  function handleToggleSelectAll() {
    const currentFilteredIds = getFilteredAccounts().map((a) => a.id);
    const isAllSelected =
      currentFilteredIds.length > 0 &&
      currentFilteredIds.every((id) => selectedAccountIds.value.has(id));
    const next = new Set(selectedAccountIds.value);
    if (isAllSelected) {
      for (const id of currentFilteredIds) {
        next.delete(id);
      }
    } else {
      for (const id of currentFilteredIds) {
        next.add(id);
      }
    }
    selectedAccountIds.value = next;
    selectionEpoch.value += 1;
  }

  function handleSelectAllFiltered() {
    const next = new Set(selectedAccountIds.value);
    for (const a of getFilteredAccounts()) {
      next.add(a.id);
    }
    selectedAccountIds.value = next;
    selectionEpoch.value += 1;
  }

  function clearSelection() {
    selectedAccountIds.value = new Set();
    selectionEpoch.value += 1;
  }

  function pruneAgainstAccounts(list: GoogleAccount[]) {
    const pruned = pruneSelectedIds(
      selectedAccountIds.value,
      list.map((a) => a.id)
    );
    if (pruned.size !== selectedAccountIds.value.size) {
      selectedAccountIds.value = pruned;
      selectionEpoch.value += 1;
    }
  }

  function deleteSelectedId(id: string) {
    if (!selectedAccountIds.value.has(id)) return;
    const next = new Set(selectedAccountIds.value);
    next.delete(id);
    selectedAccountIds.value = next;
    selectionEpoch.value += 1;
  }

  return {
    selectedAccountIds,
    selectionEpoch,
    hiddenSelectedCount,
    handleToggleSelect,
    handleSelectRange,
    handleInvertSelection,
    handleToggleSelectAll,
    handleSelectAllFiltered,
    clearSelection,
    pruneAgainstAccounts,
    deleteSelectedId,
  };
}
