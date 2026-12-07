import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import type { GoogleAccount } from '../src/types';

/**
 * Filter accounts fuzzy matching logic matching OAuthModal.vue
 */
export function filterOAuthAccounts(
  accounts: GoogleAccount[],
  tab: 'all' | 'unauth' | 'authed',
  searchQuery: string
): GoogleAccount[] {
  let list = accounts.filter((a) => {
    const t = (a.account_type || '').trim().toLowerCase();
    return !t || t === 'google' || t === 'general';
  });
  if (tab === 'unauth') {
    list = list.filter((a) => !a.oauth_authorized);
  } else if (tab === 'authed') {
    list = list.filter((a) => Boolean(a.oauth_authorized));
  }

  const query = searchQuery.trim().toLowerCase();
  if (query) {
    list = list.filter((a) => {
      const email = (a.account_email || '').toLowerCase();
      const name = (a.account_name || '').toLowerCase();
      const group = (a.group || '').toLowerCase();
      const proxy = (a.proxy_node || a.proxy_url || '').toLowerCase();
      const notes = (a.notes || '').toLowerCase();
      return (
        email.includes(query) ||
        name.includes(query) ||
        group.includes(query) ||
        proxy.includes(query) ||
        notes.includes(query)
      );
    });
  }

  return [...list].sort((a, b) => {
    const aAuth = a.oauth_authorized ? 1 : 0;
    const bAuth = b.oauth_authorized ? 1 : 0;
    if (aAuth !== bAuth) {
      return aAuth - bAuth;
    }
    return (a.account_email || '').localeCompare(b.account_email || '');
  });
}

describe('OAuthModal fuzzy search and filtering', () => {
  const dummyAccounts: GoogleAccount[] = [
    {
      id: '1',
      account_type: 'Google',
      account_email: 'nelliluangralh231@gmail.com',
      account_name: 'jio号12',
      group: 'Jio组',
      proxy_node: '🇺🇸 美国A01 | IEPL | x1.5',
      proxy_url: '',
      node_locked: true,
      oauth_authorized: true,
      password: 'pwd',
      password_modified: false,
      recovery_email: '',
      recovery_phone: '',
      two_factor_secret: '',
      initial_two_factor_secret: '',
      twofa_modified: false,
      purchase_date: '',
      deactivated_date: '',
      reg_year: '',
      reg_region: '',
      notes: 'VIP专用账号',
      fp_config_json: '',
      created_at: 0,
      updated_at: 0,
    },
    {
      id: '2',
      account_type: 'Google',
      account_email: 'nnovikasevanth@gmail.com',
      account_name: '学生号8',
      group: '学生组',
      proxy_node: '🇭🇰 香港B02 | IPLC | x1.0',
      proxy_url: '',
      node_locked: false,
      oauth_authorized: false,
      password: 'pwd',
      password_modified: false,
      recovery_email: '',
      recovery_phone: '',
      two_factor_secret: '',
      initial_two_factor_secret: '',
      twofa_modified: false,
      purchase_date: '',
      deactivated_date: '',
      reg_year: '',
      reg_region: '',
      notes: '备用账号',
      fp_config_json: '',
      created_at: 0,
      updated_at: 0,
    },
    {
      id: '3',
      account_type: 'ChatGPT',
      account_email: 'openai_acc@chat.com',
      account_name: 'GPT4',
      group: 'OpenAI',
      proxy_node: '',
      proxy_url: '',
      node_locked: false,
      oauth_authorized: false,
      password: 'pwd',
      password_modified: false,
      recovery_email: '',
      recovery_phone: '',
      two_factor_secret: '',
      initial_two_factor_secret: '',
      twofa_modified: false,
      purchase_date: '',
      deactivated_date: '',
      reg_year: '',
      reg_region: '',
      notes: '',
      fp_config_json: '',
      created_at: 0,
      updated_at: 0,
    },
  ];

  it('filters out non-Google/non-General accounts automatically', () => {
    const res = filterOAuthAccounts(dummyAccounts, 'all', '');
    assert.equal(res.length, 2);
    assert.ok(res.every((a) => a.account_type === 'Google' || a.account_type === 'General'));

    const withGeneral: GoogleAccount[] = [
      ...dummyAccounts,
      {
        ...dummyAccounts[1],
        id: '4',
        account_type: 'General',
        account_email: 'unified@example.com',
      },
    ];
    const resWithGen = filterOAuthAccounts(withGeneral, 'all', '');
    assert.equal(resWithGen.length, 3);
    assert.ok(resWithGen.some((a) => a.account_type === 'General'));
  });

  it('filters by status tabs (unauth / authed)', () => {
    const unauth = filterOAuthAccounts(dummyAccounts, 'unauth', '');
    assert.equal(unauth.length, 1);
    assert.equal(unauth[0].account_email, 'nnovikasevanth@gmail.com');

    const authed = filterOAuthAccounts(dummyAccounts, 'authed', '');
    assert.equal(authed.length, 1);
    assert.equal(authed[0].account_email, 'nelliluangralh231@gmail.com');
  });

  it('performs fuzzy matching by email substring', () => {
    const res = filterOAuthAccounts(dummyAccounts, 'all', 'nnovika');
    assert.equal(res.length, 1);
    assert.equal(res[0].id, '2');
  });

  it('performs fuzzy matching by alias name', () => {
    const res = filterOAuthAccounts(dummyAccounts, 'all', 'jio号');
    assert.equal(res.length, 1);
    assert.equal(res[0].id, '1');
  });

  it('performs fuzzy matching by proxy node and notes', () => {
    const byNode = filterOAuthAccounts(dummyAccounts, 'all', '香港');
    assert.equal(byNode.length, 1);
    assert.equal(byNode[0].id, '2');

    const byNotes = filterOAuthAccounts(dummyAccounts, 'all', 'VIP专用');
    assert.equal(byNotes.length, 1);
    assert.equal(byNotes[0].id, '1');
  });

  it('prioritizes unauth accounts at the top when sorting', () => {
    const res = filterOAuthAccounts(dummyAccounts, 'all', '');
    assert.equal(res[0].oauth_authorized, false);
    assert.equal(res[1].oauth_authorized, true);
  });
});
