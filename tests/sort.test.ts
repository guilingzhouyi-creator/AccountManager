/**
 * Module: Account Collation & Natural Sort Unit Test Suite
 * File Path: tests/sort.test.ts
 * Architecture Role: Verification & Regression Test Suite
 * Dependencies & Triggers:
 *   - Executed via `npm test` using Node.js built-in test runner (`node:test`).
 *   - Tests `src/utils/sort.ts`.
 * Responsibilities:
 *   - Assert natural alphanumeric comparison across embedded numerals and Chinese characters.
 *   - Verify group-first clustering, ascending/descending names, and active status sorting.
 * Exit Semantics & Design Rationale:
 *   - Exits non-zero on assertion failure to guard continuous integration.
 *   - Human-Recoverable Operations Protocol:
 *     - Provides pinpoint assert failure messages comparing resulting list orders.
 *   - Agent Quick Reference:
 *     - Runner: `node --experimental-strip-types --test tests/sort.test.ts`
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { sortAccounts, naturalCompare } from '../src/utils/sort.ts';
import type { GoogleAccount } from '../src/types.ts';

function createMockAccount(partial: Partial<GoogleAccount>): GoogleAccount {
  return {
    id: partial.id || Math.random().toString(),
    account_type: partial.account_type || 'Google',
    account_email: partial.account_email || 'test@example.com',
    account_name: partial.account_name || '',
    group: partial.group || '',
    password: partial.password || 'pwd',
    recovery_email: '',
    recovery_phone: '',
    two_factor_secret: '',
    notes: '',
    created_at: partial.created_at || '2026-01-01T00:00:00Z',
    password_modified: false,
    twofa_modified: false,
    oauth_authorized: partial.oauth_authorized ?? false,
    oauth_authorized_at: partial.oauth_authorized_at ?? 0,
    deactivated_date: partial.deactivated_date || null,
  };
}

test('naturalCompare properly sorts numbers in text (e.g. Jio号2 < Jio号10)', () => {
  assert.ok(naturalCompare('Jio号2', 'Jio号10') < 0);
  assert.ok(naturalCompare('学生号2', '学生号4') < 0);
  assert.ok(naturalCompare('item-1', 'item-2') < 0);
  assert.ok(naturalCompare('item-2', 'item-10') < 0);
  assert.ok(naturalCompare('item-9', 'item-10') < 0);
});

test('sortAccounts by group clusters same group together and sorts by natural name inside group', () => {
  const accounts: GoogleAccount[] = [
    createMockAccount({ group: 'Jio组', account_name: '学生号3', account_email: 'jio3@example.com' }),
    createMockAccount({ group: '学生组', account_name: '学生号2', account_email: 'stu2@example.com' }),
    createMockAccount({ group: '学生组', account_name: '学生号4', account_email: 'stu4@example.com' }),
    createMockAccount({ group: 'Jio组', account_name: 'Jio号2', account_email: 'jio2@example.com' }),
    createMockAccount({ group: 'Jio组', account_name: 'Jio号10', account_email: 'jio10@example.com' }),
    createMockAccount({ group: '', account_name: '未分组号1', account_email: 'none1@example.com' }),
  ];

  const sorted = sortAccounts(accounts, 'group');

  // Verify that all accounts of same group are clustered adjacent to each other
  const groupOrder = sorted.map((a) => a.group);
  
  // Named groups first, empty groups last
  assert.equal(groupOrder[sorted.length - 1], '');

  // Verify no interleaving of groups: group transitions count
  let transitions = 0;
  for (let i = 1; i < groupOrder.length; i++) {
    if (groupOrder[i] !== groupOrder[i - 1]) {
      transitions++;
    }
  }
  // With 2 named groups + 1 empty group, exactly 2 transitions
  assert.equal(transitions, 2);

  // Check that inside Jio组, Jio号2 comes before Jio号10
  const jioAccounts = sorted.filter((a) => a.group === 'Jio组');
  const jioNames = jioAccounts.map((a) => a.account_name);
  const idx2 = jioNames.indexOf('Jio号2');
  const idx10 = jioNames.indexOf('Jio号10');
  assert.ok(idx2 < idx10, 'Jio号2 should precede Jio号10');
});

test('sortAccounts by name_asc and name_desc', () => {
  const accounts = [
    createMockAccount({ account_name: 'Alpha 10' }),
    createMockAccount({ account_name: 'Alpha 2' }),
    createMockAccount({ account_name: 'Beta 1' }),
  ];

  const asc = sortAccounts(accounts, 'name_asc').map((a) => a.account_name);
  assert.deepEqual(asc, ['Alpha 2', 'Alpha 10', 'Beta 1']);

  const desc = sortAccounts(accounts, 'name_desc').map((a) => a.account_name);
  assert.deepEqual(desc, ['Beta 1', 'Alpha 10', 'Alpha 2']);
});

test('sortAccounts by email_asc and email_desc', () => {
  const accounts = [
    createMockAccount({ account_email: 'charlie@gmail.com' }),
    createMockAccount({ account_email: 'alice@gmail.com' }),
    createMockAccount({ account_email: 'bob@gmail.com' }),
  ];

  const asc = sortAccounts(accounts, 'email_asc').map((a) => a.account_email);
  assert.deepEqual(asc, ['alice@gmail.com', 'bob@gmail.com', 'charlie@gmail.com']);

  const desc = sortAccounts(accounts, 'email_desc').map((a) => a.account_email);
  assert.deepEqual(desc, ['charlie@gmail.com', 'bob@gmail.com', 'alice@gmail.com']);
});

test('sortAccounts by status prioritizes active over deactivated', () => {
  const accounts = [
    createMockAccount({ account_name: 'Acc1', deactivated_date: '2026-01-01' }),
    createMockAccount({ account_name: 'Acc2', deactivated_date: null }),
  ];

  const sorted = sortAccounts(accounts, 'status');
  assert.equal(sorted[0].account_name, 'Acc2');
  assert.equal(sorted[1].account_name, 'Acc1');
});

test('oauth_authorized status flags and unauthenticated prioritization', () => {
  const accounts: GoogleAccount[] = [
    createMockAccount({ account_name: 'Authed 1', oauth_authorized: true, oauth_authorized_at: 1700000000 }),
    createMockAccount({ account_name: 'Pending 1', oauth_authorized: false }),
    createMockAccount({ account_name: 'Authed 2', oauth_authorized: true }),
    createMockAccount({ account_name: 'Pending 2', oauth_authorized: false }),
  ];

  // Prioritize unauthenticated accounts to top
  const prioritized = [...accounts].sort((a, b) => {
    const aAuth = a.oauth_authorized ? 1 : 0;
    const bAuth = b.oauth_authorized ? 1 : 0;
    return aAuth - bAuth;
  });

  // Test sortAccounts with oauth_unauth_first mode
  const sortedByOAuth = sortAccounts(accounts, 'oauth_unauth_first');
  assert.equal(sortedByOAuth[0].oauth_authorized, false);
  assert.equal(sortedByOAuth[1].oauth_authorized, false);
  assert.equal(sortedByOAuth[2].oauth_authorized, true);
  assert.equal(sortedByOAuth[3].oauth_authorized, true);

  // Filter unauth vs authed
  const unauth = accounts.filter((a) => !a.oauth_authorized);
  const authed = accounts.filter((a) => a.oauth_authorized);
  assert.equal(unauth.length, 2);
  assert.equal(authed.length, 2);
});

