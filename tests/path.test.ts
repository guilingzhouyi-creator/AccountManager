import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  normalizePath,
  arePathsEqual,
  getFileName,
  formatDisplayPath,
  sortVaultMetadata,
} from '../src/utils/path.ts';
import type { VaultFileMetadata } from '../src/types.ts';

test('normalizePath standardizes Windows backslashes and quotes', () => {
  assert.equal(
    normalizePath('C:\\Users\\guiling\\.google_account_manager\\accounts.vault'),
    'C:/Users/guiling/.google_account_manager/accounts.vault'
  );
  assert.equal(
    normalizePath('"C:\\My Dir\\accounts.vault"'),
    'C:/My Dir/accounts.vault'
  );
  assert.equal(
    normalizePath('c:/users/test//vault.vault/'),
    'C:/users/test/vault.vault'
  );
  assert.equal(normalizePath(''), '');
});

test('arePathsEqual recognizes identical paths regardless of slashes or casing', () => {
  const winBackslash = 'C:\\Users\\guiling\\.google_account_manager\\accounts.vault';
  const winForwardSlash = 'c:/users/guiling/.google_account_manager/accounts.vault';
  const quoted = '"C:\\Users\\guiling\\.google_account_manager\\accounts.vault"';

  assert.equal(arePathsEqual(winBackslash, winForwardSlash), true);
  assert.equal(arePathsEqual(winBackslash, quoted), true);
  assert.equal(arePathsEqual(winBackslash, 'C:\\Other\\accounts.vault'), false);
  assert.equal(arePathsEqual(null, winBackslash), false);
  assert.equal(arePathsEqual('', ''), false);
});

test('getFileName extracts basename from various path formats', () => {
  assert.equal(
    getFileName('C:\\Users\\admin\\.google_account_manager\\accounts2.vault'),
    'accounts2.vault'
  );
  assert.equal(
    getFileName('/home/user/.google_account_manager/accounts.vault'),
    'accounts.vault'
  );
  assert.equal(getFileName('simple.vault'), 'simple.vault');
  assert.equal(getFileName(''), '');
});

test('formatDisplayPath generates compact display paths', () => {
  assert.equal(
    formatDisplayPath('C:\\Users\\guiling\\.google_account_manager\\accounts.vault', 2),
    '.../.google_account_manager/accounts.vault'
  );
  assert.equal(formatDisplayPath('accounts.vault', 2), 'accounts.vault');
  assert.equal(formatDisplayPath(null), '未加载');
  assert.equal(formatDisplayPath(''), '未加载');
});

test('sortVaultMetadata accurately sorts by current pinned, existence, time, and natural filename', () => {
  const vaultAlpha: VaultFileMetadata = {
    raw_path: 'C:/vaults/accounts10.vault',
    absolute_path: 'C:/vaults/accounts10.vault',
    file_name: 'accounts10.vault',
    parent_dir: 'C:/vaults',
    exists: true,
    is_file: true,
    size_bytes: 1000,
    formatted_size: '1 KB',
    modified_at: '2026-11-01 12:00',
    is_valid_vault: true,
    is_dir_writable: true,
  };

  const vaultBeta: VaultFileMetadata = {
    raw_path: 'C:/vaults/accounts2.vault',
    absolute_path: 'C:/vaults/accounts2.vault',
    file_name: 'accounts2.vault',
    parent_dir: 'C:/vaults',
    exists: true,
    is_file: true,
    size_bytes: 2000,
    formatted_size: '2 KB',
    modified_at: '2026-11-03 14:00',
    is_valid_vault: true,
    is_dir_writable: true,
  };

  const vaultGamma: VaultFileMetadata = {
    raw_path: 'C:/vaults/accounts3.vault',
    absolute_path: 'C:/vaults/accounts3.vault',
    file_name: 'accounts3.vault',
    parent_dir: 'C:/vaults',
    exists: false,
    is_file: false,
    size_bytes: 0,
    formatted_size: '0 B',
    modified_at: null,
    is_valid_vault: false,
    is_dir_writable: true,
  };

  // When no currentPath is specified:
  // vaultBeta (latest modified, exists: true) > vaultAlpha (older modified, exists: true) > vaultGamma (exists: false)
  const sorted = sortVaultMetadata([vaultAlpha, vaultGamma, vaultBeta]);
  assert.equal(sorted[0].file_name, 'accounts2.vault');
  assert.equal(sorted[1].file_name, 'accounts10.vault');
  assert.equal(sorted[2].file_name, 'accounts3.vault');

  // When vaultAlpha is specified as currentPath, it is pinned first!
  const sortedWithPinned = sortVaultMetadata(
    [vaultAlpha, vaultGamma, vaultBeta],
    'c:\\vaults\\accounts10.vault'
  );
  assert.equal(sortedWithPinned[0].file_name, 'accounts10.vault');
  assert.equal(sortedWithPinned[1].file_name, 'accounts2.vault');
  assert.equal(sortedWithPinned[2].file_name, 'accounts3.vault');
});
