/**
 * Module: Shared Account Clipboard & Sandbox Launch Actions
 * File Path: src/composables/useAccountActions.ts
 * Architecture Role: Presentation Composable for Account Card & Table Views
 * Responsibilities:
 *   - Copy sensitive credentials with 30-second clipboard clear feedback.
 *   - Launch isolated browser sandboxes and propagate proxy-rebound state updates.
 */

import { ref, onUnmounted, type Ref } from 'vue';
import type { AccountEntity } from '../types';
import { api } from '../api';
import { copyToClipboard, copySensitiveToClipboard } from '../utils/clipboard';

const DEFAULT_TOAST_DURATION_MS = 1800;

/** Callbacks and timing overrides for `useAccountActions`. */
export interface AccountActionOptions {
  onProxyRebound?: (accountId: string, proxyUrl: string, proxyNode: string) => void;
  onNotify?: (msg: string) => void;
  toastDurationMs?: number;
}

/** Returned reactive state and helpers from `useAccountActions`. */
export interface UseAccountActionsResult {
  toastMessage: Ref<string>;
  launching: Ref<boolean>;
  showToast: (msg: string) => void;
  copyText: (text: string, label: string) => Promise<boolean>;
  copyTotpCode: (code?: string | null) => Promise<boolean>;
  launchBrowser: (account: AccountEntity) => Promise<void>;
}

/** Bind shared copy, toast feedback, and browser launch handlers. */
export function useAccountActions(options: AccountActionOptions = {}): UseAccountActionsResult {
  const toastMessage = ref('');
  const launching = ref(false);
  let toastTimer: number | null = null;
  const duration = options.toastDurationMs ?? DEFAULT_TOAST_DURATION_MS;

  function showToast(msg: string): void {
    toastMessage.value = msg;
    options.onNotify?.(msg);
    if (typeof window === 'undefined') return;
    if (toastTimer !== null) clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => {
      if (toastMessage.value === msg) {
        toastMessage.value = '';
      }
      toastTimer = null;
    }, duration);
  }

  async function copyText(text: string, label: string): Promise<boolean> {
    if (!text) return false;
    const isSensitive = label === '密码' || label.includes('2FA') || label.includes('密钥');
    const ok = isSensitive
      ? await copySensitiveToClipboard(text)
      : await copyToClipboard(text);
    if (!ok) {
      showToast('复制失败');
      return false;
    }
    showToast(isSensitive ? `已复制 ${label}（30s后自动清空）` : `已复制 ${label}`);
    return true;
  }

  async function copyTotpCode(code?: string | null): Promise<boolean> {
    if (!code || code === '------') return false;
    return copyText(code, '2FA 验证码');
  }

  async function launchBrowser(account: AccountEntity): Promise<void> {
    launching.value = true;
    try {
      const res = await api.launchBrowser(account);
      if (res.ok) {
        if (res.proxy_rebound) {
          options.onProxyRebound?.(
            account.id,
            res.effective_proxy_url || '',
            res.effective_proxy_node || ''
          );
        }
        showToast(res.warning || `🚀 指纹浏览器已启动 (${res.profile_code})`);
      } else {
        showToast(`❌ 启动失败: ${res.error || '未知错误'}`);
      }
    } catch (e: unknown) {
      showToast(`❌ 启动失败: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      launching.value = false;
    }
  }

  onUnmounted(() => {
    if (toastTimer !== null) {
      clearTimeout(toastTimer);
      toastTimer = null;
    }
  });

  return {
    toastMessage,
    launching,
    showToast,
    copyText,
    copyTotpCode,
    launchBrowser,
  };
}
