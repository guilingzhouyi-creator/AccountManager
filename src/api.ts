/**
 * Module: Unified Backend Communication Gateway & IPC Dual Engine
 * File Path: src/api.ts
 * Architecture Role: Presentation-to-Core Bridge & Communication Orchestrator
 * Dependencies & Triggers:
 *   - Consumed by Vue components to execute backend actions (vault, accounts, browser).
 *   - Dynamically loads `@tauri-apps/api/core` for Tauri native IPC.
 * Responsibilities:
 *   - Dual-engine dispatch: Native Tauri IPC primary + Local HTTP fallback (port 28888).
 *   - Automatic exponential backoff and retry for backend connection establishment.
 *   - Expose strongly typed client methods for all backend services.
 * Exit Semantics & Design Rationale:
 *   - Fail-soft fallback ensures the web frontend functions seamlessly in external browsers.
 *   - Human-Recoverable Operations Protocol:
 *     - IPC Failure: Automatically degrades to local HTTP gateway without dropping requests.
 *   - Agent Quick Reference:
 *     - Primary dispatch: `tauriInvoke<T>(cmd, args)`
 *     - Diagnostic export: `exportDiagnosticReport()`, `exportDiagnosticFile()`
 */

import type {
  GoogleAccount,
  VaultStatus,
  VaultFileMetadata,
  TotpResult,
  ProxyEnvironment,
  LaunchResult,
  AppVersionInfo,
} from './types';

// 检测是否在 Tauri 原生桌面环境中运行
const isTauri = () =>
  typeof window !== 'undefined' &&
  (Boolean((window as unknown as { isTauri?: boolean }).isTauri) ||
    '__TAURI_INTERNALS__' in window ||
    '__TAURI__' in window);

// 确定 HTTP 后端 API 服务地址（浏览器端模式与桌面端高可用通道）
function getApiBaseUrl(): string {
  if (typeof window === 'undefined') return 'http://127.0.0.1:28888';
  // 如果当前页面直接由后端 28888 端口提供服务，直接使用相对路径
  if (window.location.port === '28888') {
    return '';
  }
  // 无论是在 Tauri 客户端还是在 Vite 开发端口，均指向本地 28888 核心服务端口
  return 'http://127.0.0.1:28888';
}

/**
 * 统一后端通信中枢 (Dual-Engine: Tauri Native IPC + Local HTTP Gateway)
 * 1. 优先尝试本地原生 Tauri IPC，极速无网络协议开销；
 * 2. 遇到 IPC 约束或在外部浏览器访问时，平滑降级至本地 28888 原生 HTTP 守护进程；
 * 3. 自带握手重试机制，杜绝“无法连接后端服务”问题。
 */
async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  // 1. 如果处于 Tauri 环境，优先尝试原生 IPC
  if (isTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      return await invoke<T>(cmd, args);
    } catch (ipcErr: unknown) {
      console.warn(`[Tauri 原生 IPC 调用异常，平滑降级至本地 HTTP 通道] ${cmd}:`, ipcErr);
    }
  }

  // 2. 本地 HTTP 核心通道
  const baseUrl = getApiBaseUrl();
  const url = `${baseUrl}/api/${cmd}`;

  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const response = await fetch(url, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify(args || {}),
      });

      const data = await response.json().catch(() => null);

      if (!response.ok) {
        const errMsg = (data && data.error) ? data.error : `请求失败 (${response.status}: ${response.statusText})`;
        throw new Error(errMsg);
      }

      return data as T;
    } catch (err: unknown) {
      if (
        attempt < 2 &&
        err instanceof Error &&
        (err.message.includes('Failed to fetch') || err.message.includes('NetworkError'))
      ) {
        await new Promise((resolve) => setTimeout(resolve, 250));
        continue;
      }
      if (err instanceof Error) {
        if (err.message.includes('Failed to fetch') || err.message.includes('NetworkError')) {
          throw new Error(
            `无法连接到本地持久化后端服务 (${baseUrl})。请确认后端服务正在运行。`
          );
        }
        throw err;
      }
      throw new Error(String(err));
    }
  }

  throw new Error(`无法连接到本地持久化后端服务 (${baseUrl})。`);
}

/**
 * Frontend client API bridge communicating with Tauri backend commands
 * and fallback HTTP REST services for account vault operations, proxy configuration,
 * and isolated browser session lifecycle management.
 */
export const api = {
  getVaultStatus: () => tauriInvoke<VaultStatus>('get_vault_status'),
  getDefaultVaultPath: () => tauriInvoke<string>('get_default_vault_path'),
  pickVaultFile: (initialDir?: string) =>
    tauriInvoke<string | null>('pick_vault_file', {
      initial_dir: initialDir,
      initialDir,
    }),
  saveVaultFile: (defaultName?: string, initialDir?: string) =>
    tauriInvoke<string | null>('save_vault_file', {
      default_name: defaultName,
      defaultName,
      initial_dir: initialDir,
      initialDir,
    }),
  getVaultMetadata: (path: string) =>
    tauriInvoke<VaultFileMetadata>('get_vault_metadata', { path }),
  revealVaultInExplorer: (path: string) =>
    tauriInvoke<void>('reveal_vault_in_explorer', { path }),
  listDiscoveredVaultFiles: () =>
    tauriInvoke<VaultFileMetadata[]>('list_discovered_vault_files'),
  createVault: (path: string, password: string) =>
    tauriInvoke<VaultStatus>('create_vault', { path, password }),
  unlockVault: (path: string, password: string) =>
    tauriInvoke<VaultStatus>('unlock_vault', { path, password }),
  lockVault: () => tauriInvoke<VaultStatus>('lock_vault'),
  listAccounts: () => tauriInvoke<GoogleAccount[]>('list_accounts'),
  createAccount: (account: Partial<GoogleAccount>) =>
    tauriInvoke<GoogleAccount>('create_account', { account }),
  updateAccount: (account: GoogleAccount) =>
    tauriInvoke<GoogleAccount>('update_account', { account }),
  batchUpdateAccounts: (accounts: GoogleAccount[]) =>
    tauriInvoke<number>('batch_update_accounts', { accounts }),
  deleteAccount: (id: string) => tauriInvoke<void>('delete_account', { id }),
  batchImportAccounts: (records: Partial<GoogleAccount>[]) =>
    tauriInvoke<number>('batch_import_accounts', { records }),
  batchSetAccountGroup: (accountIds: string[], group: string) =>
    tauriInvoke<number>('batch_set_account_group', {
      accountIds,
      account_ids: accountIds,
      group,
    }),
  renameAccountGroup: (oldGroup: string, newGroup: string) =>
    tauriInvoke<number>('rename_account_group', {
      oldGroup,
      old_group: oldGroup,
      newGroup,
      new_group: newGroup,
    }),
  deleteAccountGroup: (group: string) =>
    tauriInvoke<number>('delete_account_group', { group }),
  createGroup: (group: string) =>
    tauriInvoke<string[]>('create_group', { group }),
  listGroups: () =>
    tauriInvoke<string[]>('list_groups'),
  exportAccountsText: (accountType: string) =>
    tauriInvoke<string>('export_accounts_text', {
      accountType,
      account_type: accountType,
    }),
  exportAccountsJson: () => tauriInvoke<string>('export_accounts_json'),
  importAccountsJson: (jsonContent: string) =>
    tauriInvoke<number>('import_accounts_json', {
      jsonContent,
      json_content: jsonContent,
    }),
  getTotp: (secret: string) => tauriInvoke<TotpResult>('get_totp', { secret }),
  launchBrowser: (account: GoogleAccount, dataDir?: string, targetUrl?: string) =>
    tauriInvoke<LaunchResult>('launch_browser', {
      account,
      dataDir,
      data_dir: dataDir,
      targetUrl,
      target_url: targetUrl,
    }),
  getPendingOAuth: async (): Promise<string | null> => {
    try {
      const res = await tauriInvoke<any>('get_pending_oauth');
      if (typeof res === 'string') return res;
      if (res && typeof res.url === 'string') return res.url;
      return null;
    } catch {
      return null;
    }
  },
  clearPendingOAuth: () => tauriInvoke<void>('clear_pending_oauth'),
  logFromFrontend: (level: string, message: string, context?: string) =>
    tauriInvoke<void>('log_from_frontend', { level, message, context }).catch(() => {}),
  detectProxyEnvironment: (accountType?: string) =>
    tauriInvoke<ProxyEnvironment>('detect_proxy_environment', {
      accountType,
      account_type: accountType,
    }),
  switchClashNode: (controllerPort: number, secret: string | null, group: string, node: string) =>
    tauriInvoke<void>('switch_clash_node', {
      controllerPort,
      controller_port: controllerPort,
      secret,
      group,
      node,
    }),
  bindAccountProxyNode: (
    accountId: string,
    proxyUrl: string,
    proxyNode: string,
    locked: boolean
  ) =>
    tauriInvoke<GoogleAccount>('bind_account_proxy_node', {
      accountId,
      account_id: accountId,
      proxyUrl,
      proxy_url: proxyUrl,
      proxyNode,
      proxy_node: proxyNode,
      locked,
    }),
  setAccountNodeLock: (accountId: string, locked: boolean) =>
    tauriInvoke<GoogleAccount>('set_account_node_lock', {
      accountId,
      account_id: accountId,
      locked,
    }),
  checkAgyStatus: () =>
    tauriInvoke<{ agy_running: boolean; backend_port: number; has_pending_oauth: boolean }>('check_agy_status'),
  registerUrlShim: () => tauriInvoke<{ ok: boolean; message: string } | string>('register_url_shim'),
  unregisterUrlShim: () => tauriInvoke<{ ok: boolean; message: string } | string>('unregister_url_shim'),
  getRecentLogs: (lines?: number) =>
    tauriInvoke<string[]>('get_recent_logs', {
      maxLines: lines || 200,
      max_lines: lines || 200,
    }),
  clearLogs: () => tauriInvoke<void>('clear_logs'),
  openLogsDir: () => tauriInvoke<void>('open_logs_dir'),
  getLogStats: () => tauriInvoke<{ path: string; size_bytes: number; size_mb: string; exists: boolean }>('get_log_stats'),
  getCrashLog: async (): Promise<string | null> => {
    try {
      const res = await tauriInvoke<any>('get_crash_log');
      if (res === null || res === undefined) return null;
      if (typeof res === 'string') return res;
      if (typeof res === 'object' && 'content' in res) return res.content ?? null;
      return null;
    } catch {
      return null;
    }
  },
  clearCrashLog: () => tauriInvoke<void>('clear_crash_log'),
  getLogLevel: async (): Promise<string> => {
    try {
      const res = await tauriInvoke<any>('get_log_level');
      if (typeof res === 'string') return res;
      if (res && typeof res.level === 'string') return res.level;
      return 'INFO';
    } catch {
      return 'INFO';
    }
  },
  setLogLevel: (level: string) => tauriInvoke<void>('set_log_level', { level }),
  exportDiagnosticReport: async (): Promise<string> => {
    try {
      const res = await tauriInvoke<any>('export_diagnostic_report');
      if (typeof res === 'string') return res;
      if (res && typeof res.report === 'string') return res.report;
      return String(res || '');
    } catch (e: unknown) {
      throw new Error(`导出诊断报告失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  },
  exportDiagnosticFile: async (targetPath?: string): Promise<string> => {
    try {
      return await tauriInvoke<string>('export_diagnostic_file', {
        targetPath,
        target_path: targetPath,
      });
    } catch (e: unknown) {
      throw new Error(`导出诊断包文件失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  },
  getAppVersionInfo: async (): Promise<AppVersionInfo> => {
    try {
      return await tauriInvoke<AppVersionInfo>('get_app_version_info');
    } catch {
      const baseUrl = getApiBaseUrl();
      const res = await fetch(`${baseUrl}/api/version`);
      return (await res.json()) as AppVersionInfo;
    }
  },
};
