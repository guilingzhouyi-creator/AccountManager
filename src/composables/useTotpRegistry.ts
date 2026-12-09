/**
 * Module: Centralized Singleton TOTP Countdown & Secret Cache Registry
 * File Path: src/composables/useTotpRegistry.ts
 * Architecture Role: Shared 30-Second TOTP Synchronization Composable
 * Responsibilities:
 *   - Maintain a single ref-counted 1-second interval timer across all views.
 *   - Deduplicate `api.getTotp` requests per normalized secret within each 30s epoch.
 */

import { ref, watch, onUnmounted, type Ref } from 'vue';
import type { TotpResult } from '../types';
import { api } from '../api';

const PERIOD_SECONDS = 30;
const TICK_INTERVAL_MS = 1000;
const MS_PER_SECOND = 1000;
const TOTP_CODE_LENGTH = 6;
const TOTP_SPLIT_INDEX = 3;
const UNSET_CODE = '------';

const remainingSeconds = ref<number>(
  PERIOD_SECONDS - (Math.floor(Date.now() / MS_PER_SECOND) % PERIOD_SECONDS)
);
const currentPeriod = ref<number>(Math.floor(Date.now() / MS_PER_SECOND / PERIOD_SECONDS));
const totpCache = ref<Record<string, TotpResult>>({});

const secretPeriodMap = new Map<string, number>();
const inFlightMap = new Map<string, Promise<TotpResult | null>>();
const activeGetters = new Map<symbol, () => string[]>();

let timerId: number | null = null;

/** Returned state and helpers from `useTotpRegistry`. */
export interface UseTotpRegistryResult {
  remainingSeconds: Ref<number>;
  totpCache: Ref<Record<string, TotpResult>>;
  getTotpCode: (secret?: string | null) => string;
  formatTotpCode: (code?: string | null) => string;
  refreshSecrets: (secrets: string[], force?: boolean) => Promise<void>;
}

function computeTiming(): void {
  const nowSec = Math.floor(Date.now() / MS_PER_SECOND);
  const nextRem = PERIOD_SECONDS - (nowSec % PERIOD_SECONDS);
  const nextPeriod = Math.floor(nowSec / PERIOD_SECONDS);
  remainingSeconds.value = nextRem;
  if (nextPeriod !== currentPeriod.value) {
    currentPeriod.value = nextPeriod;
    void refreshAllTracked(true);
  }
}

function ensureTimerRunning(): void {
  if (timerId !== null || typeof window === 'undefined') return;
  computeTiming();
  timerId = window.setInterval(computeTiming, TICK_INTERVAL_MS);
}

function maybeStopTimer(): void {
  if (activeGetters.size === 0 && timerId !== null && typeof window !== 'undefined') {
    window.clearInterval(timerId);
    timerId = null;
  }
}

async function fetchOneSecret(secret: string, period: number, force: boolean): Promise<void> {
  const key = secret.trim();
  if (!key) return;

  if (!force && secretPeriodMap.get(key) === period && totpCache.value[key]) {
    return;
  }

  let pending = inFlightMap.get(key);
  if (!pending) {
    pending = api
      .getTotp(key)
      .then((res) => {
        totpCache.value = { ...totpCache.value, [key]: res };
        secretPeriodMap.set(key, period);
        return res;
      })
      .catch(() => null)
      .finally(() => {
        inFlightMap.delete(key);
      });
    inFlightMap.set(key, pending);
  }
  await pending;
}

/** Fetch missing or rotated TOTP codes for a list of 2FA secrets (deduplicated per secret). */
export async function refreshSecrets(secrets: string[], force = false): Promise<void> {
  const unique = Array.from(new Set(secrets.map((s) => s.trim()).filter(Boolean)));
  if (unique.length === 0) return;
  const period = currentPeriod.value;
  await Promise.all(unique.map((s) => fetchOneSecret(s, period, force)));
}

async function refreshAllTracked(force = false): Promise<void> {
  const collected: string[] = [];
  for (const getter of activeGetters.values()) {
    collected.push(...getter());
  }
  await refreshSecrets(collected, force);
}

/** Format a 6-digit TOTP string into spaced groups (`123 456`) for readability. */
export function formatTotpCode(code?: string | null): string {
  if (!code || code === UNSET_CODE || code.length !== TOTP_CODE_LENGTH) {
    return '--- ---';
  }
  return `${code.slice(0, TOTP_SPLIT_INDEX)} ${code.slice(TOTP_SPLIT_INDEX)}`;
}

/** Look up the cached 6-digit TOTP code for a given Base32 secret. */
export function getTotpCode(secret?: string | null): string {
  const key = (secret || '').trim();
  if (!key) return UNSET_CODE;
  return totpCache.value[key]?.code || UNSET_CODE;
}

/** Register a consumer with the shared 30-second TOTP ticker and deduplicated code cache. */
export function useTotpRegistry(secretsGetter?: () => string[]): UseTotpRegistryResult {
  const token = Symbol('totp-consumer');
  activeGetters.set(token, secretsGetter || (() => []));
  ensureTimerRunning();

  if (secretsGetter) {
    watch(
      () => secretsGetter().map((s) => s.trim()).filter(Boolean).join('|'),
      () => {
        void refreshSecrets(secretsGetter(), false);
      },
      { immediate: true }
    );
  }

  onUnmounted(() => {
    activeGetters.delete(token);
    maybeStopTimer();
  });

  return {
    remainingSeconds,
    totpCache,
    getTotpCode,
    formatTotpCode,
    refreshSecrets,
  };
}
