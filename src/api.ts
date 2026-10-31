import type { GoogleAccount, VaultStatus, TotpResult } from './types';

// 检测是否在 Tauri 环境中运行
const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }
  return mockInvoke<T>(cmd, args);
}

// 开发/纯网页预览环境下的 Mock 实现
const mockAccounts: GoogleAccount[] = [
  {
    id: '1',
    account_email: 'demo.developer@gmail.com',
    account_name: 'Google 主账号 (开发者)',
    password: 'G00gle!SecurePass2026',
    recovery_email: 'backup.dev@outlook.com',
    recovery_phone: '+86 13800138000',
    two_factor_secret: 'JBSWY3DPEHPK3PXP',
    notes: 'Google Cloud & Play Console 开发者控制台认证主号',
    created_at: Date.now() - 86400000 * 10,
    updated_at: Date.now() - 86400000 * 2,
  },
  {
    id: '2',
    account_email: 'personal.cloud@gmail.com',
    account_name: '个人私用号',
    password: 'P3rsonal#Key$9988',
    recovery_email: 'my_family_rec@qq.com',
    recovery_phone: '+86 13912345678',
    two_factor_secret: 'HXDMVJECJJWSRB3HWIZR4IFUGFTMXBOZ',
    notes: 'YouTube Premium 与日常个人订阅',
    created_at: Date.now() - 86400000 * 5,
    updated_at: Date.now() - 86400000 * 1,
  },
];

let mockUnlocked = false;
let mockPath = 'C:\\Vault\\google-accounts.vault';

async function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  console.log(`[Mock Tauri] ${cmd}`, args);
  await new Promise((r) => setTimeout(r, 80));

  switch (cmd) {
    case 'get_vault_status':
      return {
        is_unlocked: mockUnlocked,
        vault_path: mockUnlocked ? mockPath : null,
        account_count: mockUnlocked ? mockAccounts.length : 0,
      } as T;
    case 'create_vault':
    case 'unlock_vault':
      mockUnlocked = true;
      mockPath = (args?.path as string) || mockPath;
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
      return acc as T;
    }
    case 'update_account': {
      const acc = args?.account as GoogleAccount;
      const idx = mockAccounts.findIndex((a) => a.id === acc.id);
      if (idx !== -1) {
        acc.updated_at = Date.now();
        mockAccounts[idx] = acc;
      }
      return acc as T;
    }
    case 'delete_account': {
      const id = args?.id as string;
      const idx = mockAccounts.findIndex((a) => a.id === id);
      if (idx !== -1) mockAccounts.splice(idx, 1);
      return undefined as T;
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
    case 'export_accounts_json':
      return JSON.stringify(mockAccounts, null, 2) as T;
    case 'import_accounts_json': {
      const list = JSON.parse(args?.json_content as string) as GoogleAccount[];
      mockAccounts.push(...list);
      return list.length as T;
    }
    default:
      throw new Error(`未实现的 Mock 命令: ${cmd}`);
  }
}

export const api = {
  getVaultStatus: () => tauriInvoke<VaultStatus>('get_vault_status'),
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
  getTotp: (secret: string) => tauriInvoke<TotpResult>('get_totp', { secret }),
  exportAccountsJson: () => tauriInvoke<string>('export_accounts_json'),
  importAccountsJson: (jsonContent: string) =>
    tauriInvoke<number>('import_accounts_json', { json_content: jsonContent }),
};
