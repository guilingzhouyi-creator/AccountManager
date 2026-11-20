/**
 * Module: Group Helper & Alias Generator Unit Test Suite
 * File Path: tests/group-helper.test.ts
 * Architecture Role: Verification & Regression Test Suite
 * Dependencies & Triggers:
 *   - Executed via `npm test` using Node.js built-in test runner (`node:test`).
 *   - Tests `src/utils/group-helper.ts`.
 * Responsibilities:
 *   - Assert `XXX分组` naming normalization across single inputs, legacy names, and edge cases.
 *   - Verify group prefix extraction and alias synthesis (`XX1`, `XX2`, `XX3`...).
 *   - Verify incremental index calculation and batch rename generation.
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import {
  normalizeGroupName,
  extractGroupPrefix,
  generateGroupAlias,
  getNextGroupIndex,
  isAutoGroupAlias,
  createGroupAliasAllocator,
  batchGenerateGroupAliases,
} from '../src/utils/group-helper.ts';
import type { GoogleAccount } from '../src/types.ts';

function createMockAccount(partial: Partial<GoogleAccount>): GoogleAccount {
  return {
    id: partial.id || Math.random().toString(),
    account_type: partial.account_type || 'Google',
    account_email: partial.account_email || 'test@example.com',
    account_name: partial.account_name || '',
    group: partial.group || '',
    password: '',
    password_modified: false,
    recovery_email: '',
    recovery_phone: '',
    two_factor_secret: '',
    initial_two_factor_secret: '',
    twofa_modified: false,
    purchase_date: '2026-11-06',
    deactivated_date: '',
    reg_year: '',
    reg_region: '',
    notes: '',
    fp_config_json: '',
    proxy_url: '',
    proxy_node: '',
    node_locked: false,
    oauth_authorized: false,
    oauth_authorized_at: 0,
    created_at: 1000,
    updated_at: 1000,
  };
}

test('normalizeGroupName standardizes all group names to XXX分组 format', () => {
  assert.equal(normalizeGroupName('Google'), 'Google分组');
  assert.equal(normalizeGroupName('Google分组'), 'Google分组');
  assert.equal(normalizeGroupName('  运营  '), '运营分组');
  assert.equal(normalizeGroupName('  运营分组  '), '运营分组');
  assert.equal(normalizeGroupName('Twitter分组'), 'Twitter分组');
  assert.equal(normalizeGroupName('XX'), 'XX分组');
  assert.equal(normalizeGroupName('XX分组'), 'XX分组');

  // Ungrouped / empty variations
  assert.equal(normalizeGroupName(''), '');
  assert.equal(normalizeGroupName('   '), '');
  assert.equal(normalizeGroupName('未分组'), '');
  assert.equal(normalizeGroupName('__UNGROUPED__'), '');
});

test('extractGroupPrefix extracts prefix without trailing 分组 suffix', () => {
  assert.equal(extractGroupPrefix('Google分组'), 'Google');
  assert.equal(extractGroupPrefix('Google'), 'Google');
  assert.equal(extractGroupPrefix('运营分组'), '运营');
  assert.equal(extractGroupPrefix('主号分组'), '主号');
  assert.equal(extractGroupPrefix('XX分组'), 'XX');
  assert.equal(extractGroupPrefix('分组'), '分组');
  assert.equal(extractGroupPrefix(''), '账号');
  assert.equal(extractGroupPrefix('未分组'), '账号');
});

test('generateGroupAlias formats aliases as XX1, XX2, XX3...', () => {
  assert.equal(generateGroupAlias('Google', 1), 'Google1');
  assert.equal(generateGroupAlias('Google', 2), 'Google2');
  assert.equal(generateGroupAlias('运营', 10), '运营10');
  assert.equal(generateGroupAlias('XX', 3), 'XX3');
});

test('getNextGroupIndex calculates the next available index for a given group', () => {
  const accounts: GoogleAccount[] = [
    createMockAccount({ group: 'Google分组', account_name: 'Google1' }),
    createMockAccount({ group: 'Google分组', account_name: 'Google2' }),
    createMockAccount({ group: 'Google分组', account_name: 'Google5' }),
    createMockAccount({ group: '运营分组', account_name: '运营1' }),
    createMockAccount({ group: '', account_name: '未分组账号' }),
  ];

  // In Google分组, max index is 5 -> next is 6
  assert.equal(getNextGroupIndex(accounts, 'Google分组'), 6);
  assert.equal(getNextGroupIndex(accounts, 'Google'), 6);

  // In 运营分组, max index is 1 -> next is 2
  assert.equal(getNextGroupIndex(accounts, '运营分组'), 2);

  // In a new group with no accounts, next is 1
  assert.equal(getNextGroupIndex(accounts, 'Twitter分组'), 1);
  assert.equal(getNextGroupIndex([], 'Google分组'), 1);

  // When accounts exist in group but none have numeric suffix, returns account count + 1
  const nonNumberedAccounts: GoogleAccount[] = [
    createMockAccount({ group: '测试分组', account_name: '张三' }),
    createMockAccount({ group: '测试分组', account_name: '李四' }),
  ];
  assert.equal(getNextGroupIndex(nonNumberedAccounts, '测试分组'), 3);
});

test('batchGenerateGroupAliases creates sequential aliases and target group mapping', () => {
  const allAccounts: GoogleAccount[] = [
    createMockAccount({ id: 'acc-1', group: 'Google分组', account_name: 'Google1' }),
    createMockAccount({ id: 'acc-2', group: 'Google分组', account_name: 'Google2' }),
    createMockAccount({ id: 'acc-3', group: '未分组', account_name: '旧名称A' }),
    createMockAccount({ id: 'acc-4', group: '未分组', account_name: '旧名称B' }),
  ];

  const selectedToRename = [allAccounts[2], allAccounts[3]];

  // Appending to existing Google分组 (max existing is 2 -> next is 3 and 4)
  const resultAppend = batchGenerateGroupAliases(selectedToRename, allAccounts, 'Google');
  assert.equal(resultAppend.length, 2);
  assert.deepEqual(resultAppend[0], {
    id: 'acc-3',
    newName: 'Google3',
    newGroup: 'Google分组',
  });
  assert.deepEqual(resultAppend[1], {
    id: 'acc-4',
    newName: 'Google4',
    newGroup: 'Google分组',
  });

  // Re-numbering from 1
  const resultFromOne = batchGenerateGroupAliases(
    selectedToRename,
    allAccounts,
    'Google分组',
    { startFromOne: true }
  );
  assert.equal(resultFromOne[0].newName, 'Google1');
  assert.equal(resultFromOne[1].newName, 'Google2');
});

test('isAutoGroupAlias safely handles regex metacharacters in prefix', () => {
  assert.equal(isAutoGroupAlias('C++1', 'C++'), true);
  assert.equal(isAutoGroupAlias('VIP(1)12', 'VIP(1)'), true);
  assert.equal(isAutoGroupAlias('Team[A]3', 'Team[A]'), true);
  assert.equal(isAutoGroupAlias('CustomName', 'C++'), false);
  assert.equal(isAutoGroupAlias('', 'Google'), false);
});

test('createGroupAliasAllocator increments independently per target group', () => {
  const existing: GoogleAccount[] = [
    createMockAccount({ group: 'Google分组', account_name: 'Google2' }),
    createMockAccount({ group: '运营分组', account_name: '运营1' }),
  ];

  const allocate = createGroupAliasAllocator(existing);
  assert.equal(allocate('Google分组'), 'Google3');
  assert.equal(allocate('Google分组'), 'Google4');
  assert.equal(allocate('运营分组'), '运营2');
  assert.equal(allocate('测试'), '测试1');
  assert.equal(allocate('测试分组'), '测试2');
  assert.equal(allocate(''), '');
});
