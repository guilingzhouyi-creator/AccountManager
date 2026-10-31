import type {
  GoogleAccount,
  VaultStatus,
  TotpResult,
  ProxyEnvironment,
  LaunchResult,
} from './types';

// 检测是否在 Tauri 原生桌面环境中运行
const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

// 确定 HTTP 后端 API 服务地址（浏览器端模式）
function getApiBaseUrl(): string {
  if (typeof window === 'undefined') return 'http://127.0.0.1:28888';
  // 如果当前页面直接由后端 28888 端口提供服务，直接使用相对路径
  if (window.location.port === '28888') {
    return '';
  }
  // 否则（例如运行在 Vite 开发端口 5173），回退到本地 28888 核心服务端口
  return `${window.location.protocol}//${window.location.hostname}:28888`;
}

/**
 * 统一后端 IPC / REST 通信中枢
 * 在 Tauri 环境中直接调用本地原生 Tauri IPC；
 * 在纯浏览器环境中调用已启动的原生 Rust 本地持久化后端 (端口 28888)；
 * 拒绝任何内存临时 Mock 数据，所有数据操作必须直接持久化落盘至加密 .vault 文件。
 */
async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }

  const baseUrl = getApiBaseUrl();
  const url = `${baseUrl}/api/${cmd}`;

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
    if (err instanceof Error) {
      // 增强网络连接失败提示
      if (err.message.includes('Failed to fetch') || err.message.includes('NetworkError')) {
        throw new Error(
          `无法连接到本地持久化后端服务 (${baseUrl})。请确认后端后台进程已启动：google-account-manager server 28888`
        );
      }
      throw err;
    }
    throw new Error(String(err));
  }
}

export const api = {
  getVaultStatus: () => tauriInvoke<VaultStatus>('get_vault_status'),
  getDefaultVaultPath: () => tauriInvoke<string>('get_default_vault_path'),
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
  deleteAccount: (id: string) => tauriInvoke<void>('delete_account', { id }),
  batchImportAccounts: (records: Partial<GoogleAccount>[]) =>
    tauriInvoke<number>('batch_import_accounts', { records }),
  exportAccountsText: (accountType: string) =>
    tauriInvoke<string>('export_accounts_text', { account_type: accountType }),
  exportAccountsJson: () => tauriInvoke<string>('export_accounts_json'),
  importAccountsJson: (jsonContent: string) =>
    tauriInvoke<number>('import_accounts_json', { json_content: jsonContent }),
  getTotp: (secret: string) => tauriInvoke<TotpResult>('get_totp', { secret }),
  launchBrowser: (account: GoogleAccount, dataDir?: string) =>
    tauriInvoke<LaunchResult>('launch_browser', { account, data_dir: dataDir }),
  detectProxyEnvironment: (accountType?: string) =>
    tauriInvoke<ProxyEnvironment>('detect_proxy_environment', { account_type: accountType }),
  switchClashNode: (controllerPort: number, secret: string | null, group: string, node: string) =>
    tauriInvoke<void>('switch_clash_node', {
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
      account_id: accountId,
      proxy_url: proxyUrl,
      proxy_node: proxyNode,
      locked,
    }),
  setAccountNodeLock: (accountId: string, locked: boolean) =>
    tauriInvoke<GoogleAccount>('set_account_node_lock', {
      account_id: accountId,
      locked,
    }),
};
