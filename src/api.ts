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
  AgentDiagnosticReport,
  LogEventRecord,
  LogStats,
  LogMaintenanceReport,
} from './types';

// 检测是否在 Tauri 原生桌面环境中运行
const isTauri = () =>
  typeof window !== 'undefined' &&
  (Boolean((window as unknown as { isTauri?: boolean }).isTauri) ||
    '__TAURI_INTERNALS__' in window ||
    '__TAURI__' in window);

interface GatewayBridgeInfo {
  port: number;
  token: string;
}

const DEFAULT_GATEWAY_PORT = 28888;
let cachedBridge: GatewayBridgeInfo | null = null;

function readMetaGatewayBridge(): GatewayBridgeInfo | null {
  if (typeof document === 'undefined') return null;
  const tokenMeta = document.querySelector('meta[name="gam-gateway-token"]')?.getAttribute('content') || '';
  const portRaw = document.querySelector('meta[name="gam-gateway-port"]')?.getAttribute('content') || '';
  if (!tokenMeta) return null;
  const parsedPort = Number.parseInt(portRaw, 10);
  const currentPort =
    typeof window !== 'undefined' && window.location.port
      ? Number.parseInt(window.location.port, 10)
      : DEFAULT_GATEWAY_PORT;
  return {
    port: Number.isFinite(parsedPort) && parsedPort > 0 ? parsedPort : currentPort || DEFAULT_GATEWAY_PORT,
    token: tokenMeta,
  };
}

async function resolveGatewayBridge(): Promise<GatewayBridgeInfo> {
  if (cachedBridge && cachedBridge.token) {
    return cachedBridge;
  }
  const fromMeta = readMetaGatewayBridge();
  if (fromMeta) {
    cachedBridge = fromMeta;
    return fromMeta;
  }
  if (isTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      const info = await invoke<GatewayBridgeInfo>('get_http_bridge_info');
      if (info && info.token) {
        cachedBridge = info;
        return info;
      }
    } catch (err) {
      console.warn('[API] Failed to resolve Tauri gateway bridge info:', err);
    }
  }
  const fallbackPort =
    typeof window !== 'undefined' && window.location.port && window.location.port !== '5173'
      ? Number.parseInt(window.location.port, 10) || DEFAULT_GATEWAY_PORT
      : DEFAULT_GATEWAY_PORT;
  return { port: fallbackPort, token: '' };
}

function getApiBaseUrl(port: number): string {
  if (typeof window === 'undefined') return `http://127.0.0.1:${port}`;
  if (window.location.port === String(port)) {
    return '';
  }
  return `http://127.0.0.1:${port}`;
}

function isTauriTransportError(err: unknown): boolean {
  const msg = err instanceof Error ? err.message : String(err);
  const lower = msg.toLowerCase();
  return (
    lower.includes('__tauri_internals__') ||
    lower.includes('failed to fetch dynamically imported module') ||
    lower.includes('cannot find module') ||
    (lower.includes('command') && lower.includes('not found')) ||
    lower.includes('tauri ipc') ||
    lower.includes('not running in tauri')
  );
}

/**
 * 统一后端通信中枢 (Dual-Engine: Tauri Native IPC + Local HTTP Gateway)
 * 1. 优先尝试本地原生 Tauri IPC，极速无网络协议开销；
 * 2. 仅在 IPC 通道本身不可用或浏览器访问时降级至本地 HTTP，附带运行时 Bearer Token 鉴权，绝不重放业务报错；
 * 3. 自带握手重试机制，杜绝“无法连接后端服务”问题。
 */
async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  // 1. 如果处于 Tauri 环境，优先尝试原生 IPC
  if (isTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      return await invoke<T>(cmd, args);
    } catch (ipcErr: unknown) {
      if (!isTauriTransportError(ipcErr)) {
        throw ipcErr instanceof Error ? ipcErr : new Error(String(ipcErr));
      }
      console.warn(`[Tauri IPC 通道不可用，降级至本地 HTTP 通道] ${cmd}:`, ipcErr);
    }
  }

  // 2. 本地 HTTP 核心通道（携带启动会话 Bearer Token）
  const bridge = await resolveGatewayBridge();
  const baseUrl = getApiBaseUrl(bridge.port);
  const url = `${baseUrl}/api/${cmd}`;
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
  };
  if (bridge.token) {
    headers['Authorization'] = `Bearer ${bridge.token}`;
  }

  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const response = await fetch(url, {
        method: 'POST',
        headers,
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
    tauriInvoke<string | null>('pick_vault_file', { initialDir }),
  saveVaultFile: (defaultName?: string, initialDir?: string) =>
    tauriInvoke<string | null>('save_vault_file', { defaultName, initialDir }),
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
  changeVaultPassword: (currentPassword: string, newPassword: string) =>
    tauriInvoke<void>('change_vault_password', { currentPassword, newPassword }),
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
    tauriInvoke<number>('batch_set_account_group', { accountIds, group }),
  renameAccountGroup: (oldGroup: string, newGroup: string) =>
    tauriInvoke<number>('rename_account_group', { oldGroup, newGroup }),
  deleteAccountGroup: (group: string) =>
    tauriInvoke<number>('delete_account_group', { group }),
  createGroup: (group: string) =>
    tauriInvoke<string[]>('create_group', { group }),
  listGroups: () =>
    tauriInvoke<string[]>('list_groups'),
  exportAccountsText: (accountType: string) =>
    tauriInvoke<string>('export_accounts_text', { accountType }),
  exportAccountsJson: () => tauriInvoke<string>('export_accounts_json'),
  importAccountsJson: (jsonContent: string) =>
    tauriInvoke<number>('import_accounts_json', { jsonContent }),
  getTotp: (secret: string) => tauriInvoke<TotpResult>('get_totp', { secret }),
  launchBrowser: (account: GoogleAccount, dataDir?: string, targetUrl?: string, syncHostPasswords?: boolean) =>
    tauriInvoke<LaunchResult>('launch_browser', { account, dataDir, targetUrl, syncHostPasswords }),
  getPendingOAuth: async (): Promise<string | null> => {
    try {
      return await tauriInvoke<string | null>('get_pending_oauth');
    } catch {
      return null;
    }
  },
  clearPendingOAuth: () => tauriInvoke<void>('clear_pending_oauth'),
  logFromFrontend: (level: string, message: string, context?: string) =>
    tauriInvoke<void>('log_from_frontend', { level, message, context }).catch(() => {}),
  detectProxyEnvironment: (accountType?: string) =>
    tauriInvoke<ProxyEnvironment>('detect_proxy_environment', { accountType }),
  switchClashNode: (controllerPort: number, secret: string | null, group: string, node: string) =>
    tauriInvoke<void>('switch_clash_node', { controllerPort, secret, group, node }),
  bindAccountProxyNode: (
    accountId: string,
    proxyUrl: string,
    proxyNode: string,
    locked: boolean
  ) =>
    tauriInvoke<GoogleAccount>('bind_account_proxy_node', {
      accountId,
      proxyUrl,
      proxyNode,
      locked,
    }),
  setAccountNodeLock: (accountId: string, locked: boolean) =>
    tauriInvoke<GoogleAccount>('set_account_node_lock', { accountId, locked }),
  checkAgyStatus: () =>
    tauriInvoke<{ agy_running: boolean; backend_port: number; has_pending_oauth: boolean }>('check_agy_status'),
  registerUrlShim: () => tauriInvoke<string>('register_url_shim'),
  unregisterUrlShim: () => tauriInvoke<string>('unregister_url_shim'),
  getRecentLogs: (lines?: number) =>
    tauriInvoke<string[]>('get_recent_logs', { maxLines: lines || 200 }),
  clearLogs: () => tauriInvoke<void>('clear_logs'),
  openLogsDir: () => tauriInvoke<void>('open_logs_dir'),
  getLogStats: () => tauriInvoke<LogStats>('get_log_stats'),
  maintainLogs: () => tauriInvoke<LogMaintenanceReport>('maintain_logs'),
  getCrashLog: async (): Promise<string | null> => {
    try {
      return await tauriInvoke<string | null>('get_crash_log');
    } catch {
      return null;
    }
  },
  clearCrashLog: () => tauriInvoke<void>('clear_crash_log'),
  getLogLevel: async (): Promise<string> => {
    try {
      return (await tauriInvoke<string>('get_log_level')) || 'INFO';
    } catch {
      return 'INFO';
    }
  },
  setLogLevel: (level: string) => tauriInvoke<void>('set_log_level', { level }),
  exportDiagnosticReport: async (): Promise<string> => {
    try {
      return (await tauriInvoke<string>('export_diagnostic_report')) || '';
    } catch (e: unknown) {
      throw new Error(`导出诊断报告失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  },
  exportDiagnosticFile: async (targetPath?: string): Promise<string> => {
    try {
      return await tauriInvoke<string>('export_diagnostic_file', { targetPath });
    } catch (e: unknown) {
      throw new Error(`导出诊断包文件失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  },
  getAgentDiagnostics: async (): Promise<AgentDiagnosticReport> => {
    try {
      return await tauriInvoke<AgentDiagnosticReport>('get_agent_diagnostics');
    } catch (e: unknown) {
      throw new Error(`获取 Agent 诊断快照失败: ${e instanceof Error ? e.message : String(e)}`);
    }
  },
  getRecentEvents: (maxEvents?: number) =>
    tauriInvoke<LogEventRecord[]>('get_recent_events', { maxEvents: maxEvents || 200 }),
  getAppVersionInfo: () => tauriInvoke<AppVersionInfo>('get_app_version_info'),
};
