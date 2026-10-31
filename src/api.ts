import type {
  GoogleAccount,
  VaultStatus,
  TotpResult,
  ProxyEnvironment,
  LaunchResult,
} from './types';

// 检测是否在 Tauri 环境中运行
const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }
  return mockInvoke<T>(cmd, args);
}

// 默认基础 Mock 账号
const defaultMockAccounts: GoogleAccount[] = [
  {
    id: '1',
    account_type: 'Google',
    account_email: 'demo.developer@gmail.com',
    account_name: 'Google 主账号 (开发者)',
    password: 'G00gle!SecurePass2026',
    password_modified: true,
    recovery_email: 'backup.dev@outlook.com',
    recovery_phone: '+86 13800138000',
    two_factor_secret: 'JBSWY3DPEHPK3PXP',
    initial_two_factor_secret: '',
    twofa_modified: false,
    purchase_date: '2026-01-15',
    deactivated_date: '',
    reg_year: '2024',
    reg_region: 'US',
    notes: 'Google Cloud & Play Console 认证主号',
    fp_config_json: '',
    proxy_url: 'http://127.0.0.1:7890',
    proxy_node: '🇺🇸 美国 (US) | 高速 01',
    node_locked: true,
    created_at: Date.now() - 86400000 * 10,
    updated_at: Date.now() - 86400000 * 2,
  },
  {
    id: '2',
    account_type: 'ChatGPT',
    account_email: 'openai.pro@outlook.com',
    account_name: 'ChatGPT Plus 工作团队号',
    password: 'P3rsonal#Key$9988',
    password_modified: false,
    recovery_email: 'my_family_rec@qq.com',
    recovery_phone: '+86 13912345678',
    two_factor_secret: 'HXDMVJECJJWSRB3HWIZR4IFUGFTMXBOZ',
    initial_two_factor_secret: 'HXDMVJECJJWSRB3HWIZR4IFUGFTMXBOZ',
    twofa_modified: false,
    purchase_date: '2026-02-01',
    deactivated_date: '',
    reg_year: '2025',
    reg_region: 'SG',
    notes: '订阅了 GPT-4o 团队计划，绑卡节点须锁定新加坡',
    fp_config_json: '',
    proxy_url: 'http://127.0.0.1:7890',
    proxy_node: '🇸🇬 新加坡 (SG) | 专线 02',
    node_locked: true,
    created_at: Date.now() - 86400000 * 5,
    updated_at: Date.now() - 86400000 * 1,
  },
  {
    id: '3',
    account_type: 'Google',
    account_email: 'archive.backup@gmail.com',
    account_name: '历史备用号 (已停用)',
    password: 'OldPassword#2023',
    password_modified: false,
    recovery_email: 'backup.dev@outlook.com',
    recovery_phone: '',
    two_factor_secret: '',
    initial_two_factor_secret: '',
    twofa_modified: false,
    purchase_date: '2023-05-10',
    deactivated_date: '2025-12-01',
    reg_year: '2023',
    reg_region: 'JP',
    notes: '已停用备用账号，保留历史数据',
    fp_config_json: '',
    proxy_url: '',
    proxy_node: '',
    node_locked: false,
    created_at: Date.now() - 86400000 * 60,
    updated_at: Date.now() - 86400000 * 30,
  },
];

function getMockStorage(): GoogleAccount[] {
  try {
    const raw = localStorage.getItem('google_accounts_mock_db');
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed) && parsed.length > 0) return parsed;
    }
  } catch {}
  return [...defaultMockAccounts];
}

function persistMockStorage(list: GoogleAccount[]) {
  try {
    localStorage.setItem('google_accounts_mock_db', JSON.stringify(list));
  } catch {}
}

const mockAccounts: GoogleAccount[] = getMockStorage();
let mockUnlocked = true;
let mockPath = localStorage.getItem('last_vault_path') || 'accounts.vault';

async function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  console.log(`[Mock Tauri] ${cmd}`, args);
  await new Promise((r) => setTimeout(r, 50));

  switch (cmd) {
    case 'get_vault_status':
      return {
        is_unlocked: mockUnlocked,
        vault_path: mockUnlocked ? mockPath : null,
        account_count: mockUnlocked ? mockAccounts.length : 0,
      } as T;
    case 'get_default_vault_path':
      return 'accounts.vault' as T;
    case 'create_vault':
    case 'unlock_vault':
      mockUnlocked = true;
      mockPath = (args?.path as string) || mockPath;
      try { localStorage.setItem('last_vault_path', mockPath); } catch {}
      return {
        is_unlocked: true,
        vault_path: mockPath,
        account_count: mockAccounts.length,
      } as T;
    case 'lock_vault':
      mockUnlocked = false;
      return {
        is_unlocked: false,
        vault_path: null,
        account_count: 0,
      } as T;
    case 'list_accounts':
      return [...mockAccounts] as T;
    case 'create_account': {
      const acc = args?.account as GoogleAccount;
      acc.id = Math.random().toString(36).substring(2);
      acc.created_at = Date.now();
      acc.updated_at = Date.now();
      mockAccounts.push(acc);
      persistMockStorage(mockAccounts);
      return acc as T;
    }
    case 'update_account': {
      const acc = args?.account as GoogleAccount;
      const idx = mockAccounts.findIndex((a) => a.id === acc.id);
      if (idx !== -1) {
        acc.updated_at = Date.now();
        mockAccounts[idx] = acc;
        persistMockStorage(mockAccounts);
      }
      return acc as T;
    }
    case 'delete_account': {
      const id = args?.id as string;
      const idx = mockAccounts.findIndex((a) => a.id === id);
      if (idx !== -1) {
        mockAccounts.splice(idx, 1);
        persistMockStorage(mockAccounts);
      }
      return undefined as T;
    }
    case 'batch_import_accounts': {
      const records = (args?.records || []) as GoogleAccount[];
      for (const r of records) {
        if (!r.id) r.id = Math.random().toString(36).substring(2);
        r.created_at = Date.now();
        r.updated_at = Date.now();
        mockAccounts.push(r);
      }
      persistMockStorage(mockAccounts);
      return records.length as T;
    }
    case 'export_accounts_text': {
      const type = (args?.account_type as string) || '';
      const filtered = type
        ? mockAccounts.filter((a) => a.account_type.toLowerCase() === type.toLowerCase())
        : mockAccounts;
      const lines = filtered.map(
        (a) => `${a.account_email}----${a.password}----${a.recovery_email}----${a.two_factor_secret}`
      );
      return lines.join('\n') as T;
    }
    case 'export_accounts_json':
      return JSON.stringify(mockAccounts, null, 2) as T;
    case 'import_accounts_json': {
      const list = JSON.parse(args?.json_content as string) as GoogleAccount[];
      mockAccounts.push(...list);
      persistMockStorage(mockAccounts);
      return list.length as T;
    }
    case 'get_totp': {
      const now = Math.floor(Date.now() / 1000);
      const remaining = 30 - (now % 30);
      const fakeCode = Math.floor(100000 + Math.random() * 900000).toString();
      return {
        code: fakeCode,
        remaining_seconds: remaining,
        period: 30,
      } as T;
    }
    case 'launch_browser': {
      const acc = args?.account as GoogleAccount;
      return {
        ok: true,
        profile_dir: `C:\\Users\\User\\.google_account_manager\\browsers\\acc_${acc.id}`,
        browser_path: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
        profile_code: `FP-00${acc.id}`,
        target_url: acc.account_type === 'Google' ? 'https://accounts.google.com/' : 'https://chatgpt.com/',
      } as T;
    }
    case 'detect_proxy_environment': {
      return {
        client_name: 'Clash Verge Rev (Mihomo 内核)',
        controller_online: true,
        system_proxy: { enabled: true, server: '127.0.0.1:7890' },
        ports: [
          { port: 7890, url: 'http://127.0.0.1:7890', label: '127.0.0.1:7890 (主混合端口)', bound_group: '' },
          { port: 7897, url: 'http://127.0.0.1:7897', label: '127.0.0.1:7897 (Meta 端口)', bound_group: '' },
        ],
        nodes: [
          { name: '🇸🇬 新加坡 01 [优质]', node_type: 'trojan', region: '🇸🇬 新加坡 (SG)', delay: 42 },
          { name: '🇸🇬 新加坡 02 [流媒体]', node_type: 'trojan', region: '🇸🇬 新加坡 (SG)', delay: 48 },
          { name: '🇺🇸 美国 01 [ChatGPT专线]', node_type: 'vmess', region: '🇺🇸 美国 (US)', delay: 145 },
          { name: '🇯🇵 日本 01 [东京原生]', node_type: 'trojan', region: '🇯🇵 日本 (JP)', delay: 65 },
          { name: '🇨🇳 台湾 01 [中华电信]', node_type: 'ss', region: '🇨🇳 台湾 (TW)', delay: 55 },
          { name: '🇭🇰 香港 01 [BGP专线]', node_type: 'trojan', region: '🇭🇰 香港 (HK)', delay: 28 },
        ],
        active_node: '🇸🇬 新加坡 01 [优质]',
      } as T;
    }
    case 'switch_clash_node':
      return undefined as T;
    case 'bind_account_proxy_node': {
      const id = args?.account_id as string;
      const proxyUrl = args?.proxy_url as string;
      const proxyNode = args?.proxy_node as string;
      const locked = args?.locked as boolean;
      const acc = mockAccounts.find((a) => a.id === id);
      if (acc) {
        if (acc.node_locked && acc.proxy_node !== proxyNode && acc.proxy_node) {
          throw new Error('此账号已锁定代理节点，如需更换请先解除锁定');
        }
        acc.proxy_url = proxyUrl;
        acc.proxy_node = proxyNode;
        acc.node_locked = locked;
        persistMockStorage(mockAccounts);
        return acc as T;
      }
      throw new Error(`未找到账号: ${id}`);
    }
    case 'set_account_node_lock': {
      const id = args?.account_id as string;
      const locked = args?.locked as boolean;
      const acc = mockAccounts.find((a) => a.id === id);
      if (acc) {
        acc.node_locked = locked;
        persistMockStorage(mockAccounts);
        return acc as T;
      }
      throw new Error(`未找到账号: ${id}`);
    }
    default:
      throw new Error(`未实现的 Mock 命令: ${cmd}`);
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
