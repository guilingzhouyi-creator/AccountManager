/**
 * Module: Persisted UI Preferences & Idle Auto-Lock Composable
 * File Path: src/composables/useVaultSettings.ts
 */

import { ref, watch, computed, onMounted, onUnmounted } from 'vue';
import type { SortMode, ViewMode } from '../types';
import { STORAGE_KEYS } from '../constants';
import { SORT_OPTIONS } from '../utils/sort';

const DEFAULT_AUTO_LOCK_MINUTES = 15;
const ALLOWED_AUTO_LOCK_VALUES = [0, 15, 30, 60];

export function useVaultSettings(options: {
  isUnlocked: () => boolean;
  onAutoLock: (notice: string) => void;
}) {
  const parsedAutoLock = Number.parseInt(localStorage.getItem(STORAGE_KEYS.AUTO_LOCK_MINUTES) || '', 10);
  const autoLockMinutes = ref<number>(
    Number.isFinite(parsedAutoLock) && ALLOWED_AUTO_LOCK_VALUES.includes(parsedAutoLock)
      ? parsedAutoLock
      : DEFAULT_AUTO_LOCK_MINUTES
  );

  const viewMode = ref<ViewMode>('compact');
  const selectedSortMode = ref<SortMode>(
    (localStorage.getItem(STORAGE_KEYS.SORT_MODE) as SortMode) || 'group'
  );

  let lastUserActivityAt = Date.now();
  let idleAutoLockTimer: number | null = null;

  watch(autoLockMinutes, (val) => {
    localStorage.setItem(STORAGE_KEYS.AUTO_LOCK_MINUTES, String(val));
    lastUserActivityAt = Date.now();
  });

  function recordUserActivity() {
    lastUserActivityAt = Date.now();
  }

  function setSortMode(mode: SortMode) {
    selectedSortMode.value = mode;
    localStorage.setItem(STORAGE_KEYS.SORT_MODE, mode);
  }

  function setViewMode(mode: ViewMode) {
    viewMode.value = mode;
    localStorage.setItem(STORAGE_KEYS.VIEW_MODE, mode);
  }

  const currentSortOption = computed(() => {
    return SORT_OPTIONS.find((o) => o.value === selectedSortMode.value) || SORT_OPTIONS[0];
  });

  onMounted(() => {
    const savedMode = localStorage.getItem(STORAGE_KEYS.VIEW_MODE) as ViewMode | null;
    if (savedMode && ['compact', 'full', 'table'].includes(savedMode)) {
      viewMode.value = savedMode;
    }

    window.addEventListener('pointerdown', recordUserActivity, { passive: true });
    window.addEventListener('keydown', recordUserActivity, { passive: true });
    window.addEventListener('scroll', recordUserActivity, { passive: true, capture: true });
    idleAutoLockTimer = window.setInterval(() => {
      if (!options.isUnlocked() || autoLockMinutes.value <= 0) {
        return;
      }
      const idleMs = autoLockMinutes.value * 60_000;
      if (Date.now() - lastUserActivityAt >= idleMs) {
        lastUserActivityAt = Date.now();
        options.onAutoLock(`由于 ${autoLockMinutes.value} 分钟未操作，已自动锁定保险箱`);
      }
    }, 15_000);
  });

  onUnmounted(() => {
    window.removeEventListener('pointerdown', recordUserActivity);
    window.removeEventListener('keydown', recordUserActivity);
    window.removeEventListener('scroll', recordUserActivity, true);
    if (idleAutoLockTimer !== null) clearInterval(idleAutoLockTimer);
  });

  return {
    autoLockMinutes,
    viewMode,
    selectedSortMode,
    currentSortOption,
    setSortMode,
    setViewMode,
  };
}
