/**
 * Module: Agy Studio Shim & OAuth Takeover Composable
 * File Path: src/composables/useAgyOAuthBridge.ts
 */

import { ref, onMounted, onUnmounted } from 'vue';
import type { AccountEntity } from '../types';
import { api } from '../api';

export function useAgyOAuthBridge(options: {
  isUnlocked: () => boolean;
  getAccounts: () => AccountEntity[];
  setAccountAt: (idx: number, updated: AccountEntity) => void;
  loadAccounts: () => Promise<void>;
  showToast: (msg: string) => void;
}) {
  const showOAuthModal = ref(false);
  const oauthLaunchBusy = ref(false);
  const pendingOAuthUrl = ref<string | null>(null);
  const agyRunning = ref(false);
  const showAgyMenu = ref(false);

  const pendingOAuthAccountId = ref<string | null>(null);
  const pendingOAuthStartedAt = ref<number>(0);

  let oauthPollTimer: number | null = null;
  let agyStatusTimer: number | null = null;

  async function markAccountOAuthCompleted(targetAccountId?: string) {
    const id = targetAccountId || pendingOAuthAccountId.value;
    pendingOAuthAccountId.value = null;
    if (!id) {
      void options.loadAccounts();
      return;
    }

    const idx = options.getAccounts().findIndex((a) => a.id === id);
    if (idx !== -1) {
      const existing = options.getAccounts()[idx];
      if (!existing.oauth_authorized) {
        const updated: AccountEntity = {
          ...existing,
          oauth_authorized: true,
          oauth_authorized_at: Date.now(),
        };
        try {
          await api.updateAccount(updated);
          options.setAccountAt(idx, updated);
        } catch (saveErr) {
          api.logFromFrontend(
            'warn',
            `持久化账号 OAuth 状态失败: ${saveErr instanceof Error ? saveErr.message : String(saveErr)}`,
            'OAuthBridge'
          );
        }
      }
      options.showToast(`🎉 [${existing.account_email}] 已完成 Agy Studio OAuth 认证！`);
    } else {
      options.showToast('🎉 Agy Studio OAuth 认证成功完成！');
    }
    void options.loadAccounts();
  }

  async function checkPendingOAuth() {
    try {
      const url = await api.getPendingOAuth();
      if (url) {
        if (pendingOAuthUrl.value !== url) {
          pendingOAuthUrl.value = url;
          api.logFromFrontend('info', 'Queued pending OAuth request in frontend bridge: ' + url, 'App');
        }
        if (options.isUnlocked() && !showOAuthModal.value) {
          showOAuthModal.value = true;
        }
      }
    } catch {
      // Ignore polling error while locked or offline
    }
  }

  async function refreshAgyStatus() {
    try {
      const res = await api.checkAgyStatus();
      agyRunning.value = Boolean(res.agy_running);
      if (res.has_pending_oauth && !pendingOAuthUrl.value) {
        void checkPendingOAuth();
      }
      if (
        res.last_finished_at &&
        pendingOAuthStartedAt.value > 0 &&
        res.last_finished_at >= pendingOAuthStartedAt.value &&
        (pendingOAuthAccountId.value || res.last_finished_account_id)
      ) {
        pendingOAuthStartedAt.value = 0;
        await markAccountOAuthCompleted(res.last_finished_account_id || undefined);
      }
    } catch {
      // Ignore transient Agy status probe failures
    }
  }

  async function handleRegisterShim() {
    try {
      const msg = await api.registerUrlShim();
      options.showToast(msg || '已成功激活默认浏览器 OAuth 分发器');
    } catch (err: unknown) {
      options.showToast(`注册失败: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  async function handleUnregisterShim() {
    try {
      const msg = await api.unregisterUrlShim();
      options.showToast(msg || '已注销默认浏览器 OAuth 分发器');
    } catch (err: unknown) {
      options.showToast(`注销失败: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  function handleCloseOAuthModal() {
    showOAuthModal.value = false;
    api.clearPendingOAuth();
    pendingOAuthUrl.value = null;
  }

  async function handleLaunchOAuthFromModal(account: AccountEntity, url: string) {
    oauthLaunchBusy.value = true;
    try {
      const res = await api.launchBrowser(account, undefined, url);
      if (!res || !res.ok) {
        const errMsg = res?.error || '未能启动指纹浏览器';
        options.showToast(`❌ 启动失败: ${errMsg}`);
        api.logFromFrontend('error', `Failed to launch OAuth browser: ${errMsg}`, 'App');
        return;
      }
      if (res.proxy_rebound) {
        const idx = options.getAccounts().findIndex((a) => a.id === account.id);
        if (idx !== -1) {
          options.setAccountAt(idx, {
            ...options.getAccounts()[idx],
            proxy_url: res.effective_proxy_url || '',
            proxy_node: res.effective_proxy_node || '',
          });
        }
      }
      if (res.warning) {
        options.showToast(res.warning);
      }

      pendingOAuthAccountId.value = account.id;
      pendingOAuthStartedAt.value = Date.now();

      options.showToast(
        `🚀 已为 [${account.account_email}] 启动独立指纹沙箱，请在浏览器中完成 OAuth 登录授权...`
      );
      showOAuthModal.value = false;
      api.clearPendingOAuth();
      pendingOAuthUrl.value = null;
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      options.showToast(`启动失败: ${msg}`);
      api.logFromFrontend('error', `Failed to launch OAuth browser: ${msg}`, 'App');
    } finally {
      oauthLaunchBusy.value = false;
    }
  }

  async function handleToggleAccountOAuth(account: AccountEntity) {
    try {
      const nextState = !account.oauth_authorized;
      const updated: AccountEntity = {
        ...account,
        oauth_authorized: nextState,
        oauth_authorized_at: nextState ? Date.now() : 0,
      };
      await api.updateAccount(updated);
      const idx = options.getAccounts().findIndex((a) => a.id === account.id);
      if (idx !== -1) {
        options.setAccountAt(idx, updated);
      }
      const name = account.account_name || account.account_email;
      if (nextState) {
        options.showToast(`已标记 [${name}] 为「🛡️ 已完成 OAuth 认证」`);
      } else {
        options.showToast(`已将 [${name}] 恢复为「⚪ 待认证」`);
      }
    } catch (err: unknown) {
      options.showToast(`更新 OAuth 状态失败: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  onMounted(() => {
    void checkPendingOAuth();
    oauthPollTimer = window.setInterval(checkPendingOAuth, 1500);
    void refreshAgyStatus();
    agyStatusTimer = window.setInterval(refreshAgyStatus, 3000);

    if (typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window)) {
      import('@tauri-apps/api/event')
        .then(({ listen }) => {
          listen<string>('oauth-request', (event) => {
            if (event.payload) {
              pendingOAuthUrl.value = event.payload;
              if (options.isUnlocked()) {
                showOAuthModal.value = true;
              }
            }
          });
          listen<{ profile: string; account_id?: string }>('oauth-finished', (event) => {
            showOAuthModal.value = false;
            pendingOAuthUrl.value = null;
            pendingOAuthStartedAt.value = 0;
            void markAccountOAuthCompleted(event.payload?.account_id);
          });
        })
        .catch(() => {
          // Tauri event bus unavailable in pure web fallback
        });
    }
  });

  onUnmounted(() => {
    if (oauthPollTimer !== null) clearInterval(oauthPollTimer);
    if (agyStatusTimer !== null) clearInterval(agyStatusTimer);
  });

  return {
    showOAuthModal,
    oauthLaunchBusy,
    pendingOAuthUrl,
    agyRunning,
    showAgyMenu,
    checkPendingOAuth,
    handleRegisterShim,
    handleUnregisterShim,
    handleCloseOAuthModal,
    handleLaunchOAuthFromModal,
    handleToggleAccountOAuth,
  };
}
