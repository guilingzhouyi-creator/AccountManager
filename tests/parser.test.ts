/**
 * Module: Account Parsing & Masking Subsystem Unit Test Suite
 * File Path: tests/parser.test.ts
 * Architecture Role: Verification & Regression Test Suite
 * Dependencies & Triggers:
 *   - Executed via `npm test` using Node.js built-in test runner (`node:test`).
 *   - Tests `src/utils/mask.ts` and `src/utils/parser.ts`.
 * Responsibilities:
 *   - Verify email, password, and 2FA secret masking routines.
 *   - Assert parsing accuracy across various delimiter combinations and paste formats.
 * Exit Semantics & Design Rationale:
 *   - Exits non-zero on assertion failure to guard continuous integration.
 *   - Human-Recoverable Operations Protocol:
 *     - Provides pinpoint assert failure messages showing expected vs actual parsed fields.
 *   - Agent Quick Reference:
 *     - Runner: `node --experimental-strip-types --test tests/parser.test.ts`
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import {
  maskEmail,
  maskPassword,
  maskSecret,
  normalizeSecret,
} from '../src/utils/mask.ts';
import {
  normalizeDateStr,
  computeUsageInfo,
  parseSingleLine,
  parseAccountText,
} from '../src/utils/parser.ts';

test('maskEmail preserves distinguishable head and tail before @', () => {
  assert.equal(maskEmail('alice_demo01@example.com'), 'ali***01@example.com');
  assert.equal(maskEmail('bob_google99@gmail.com'), 'bob***99@gmail.com');
  assert.equal(maskEmail('ab@test.com'), 'a***b@test.com');
  assert.equal(maskEmail('a@test.com'), 'a***@test.com');
  assert.equal(maskEmail('plainusername'), 'pla***me');
});

test('maskPassword always returns 8 bullet dots', () => {
  assert.equal(maskPassword('MySecretPass#123'), '••••••••');
  assert.equal(maskPassword(''), '');
});

test('maskSecret masks center and normalizes spaces/case', () => {
  assert.equal(maskSecret('JBSWY3DPEHPK3PXP'), 'JBSW****3PXP');
  assert.equal(maskSecret('jbsw y3dp ehpk 3pxp'), 'JBSW****3PXP');
  assert.equal(maskSecret('SHORT'), '****');
  assert.equal(maskSecret(''), '');
});

test('normalizeSecret strips spaces, hyphens, uppercases, and pads with =', () => {
  assert.equal(normalizeSecret('jbsw y3dp-ehpk 3pxp'), 'JBSWY3DPEHPK3PXP');
  // 11 chars -> 16 chars with padding
  assert.equal(normalizeSecret('jbswy3dpehp'), 'JBSWY3DPEHP=====');
});

test('normalizeDateStr parses YYYY-MM-DD and MMDD formats', () => {
  assert.equal(normalizeDateStr('2026-10-21'), '2026-10-21');
  assert.equal(normalizeDateStr('2026/05/01'), '2026-05-01');
  const thisYear = new Date().getFullYear();
  assert.equal(normalizeDateStr('1021'), `${thisYear}-10-21`);
});

test('computeUsageInfo calculates active duration and deactivated days', () => {
  const activeUsage = computeUsageInfo('2026-10-20', '', '2026-10-25');
  assert.equal(activeUsage.status, 'active');
  assert.equal(activeUsage.statusLabel, '使用中');
  assert.equal(activeUsage.days, 5);
  assert.equal(activeUsage.durationText, '已使用 5 天');

  const deactUsage = computeUsageInfo('2026-10-19', '2026-10-29');
  assert.equal(deactUsage.status, 'deactivated');
  assert.equal(deactUsage.statusLabel, '已停用');
  assert.equal(deactUsage.days, 10);
  assert.equal(deactUsage.durationText, '共使用 10 天');
});

test('parseSingleLine parses 3-segment and 6-segment delimiters (----, |)', () => {
  const res3 = parseSingleLine('test@openai.com----Pass123----JBSWY3DPEHPK3PXP');
  assert.ok(res3);
  assert.equal(res3.account_email, 'test@openai.com');
  assert.equal(res3.password, 'Pass123');
  assert.equal(res3.two_factor_secret, 'JBSWY3DPEHPK3PXP');
  assert.equal(res3.account_type, 'ChatGPT');

  const res6 = parseSingleLine('myacc@gmail.com|GooglePass|rec@mail.com|JBSWY3DPEHPK3PXP|2024|US');
  assert.ok(res6);
  assert.equal(res6.account_email, 'myacc@gmail.com');
  assert.equal(res6.password, 'GooglePass');
  assert.equal(res6.recovery_email, 'rec@mail.com');
  assert.equal(res6.two_factor_secret, 'JBSWY3DPEHPK3PXP');
  assert.equal(res6.reg_year, '2024');
  assert.equal(res6.reg_region, 'US');
  assert.equal(res6.account_type, 'Google');
});

test('parseAccountText stitches multiline broken paste strings', () => {
  const brokenPaste = 'bob@gmail.com----Pass123----rec@mail.com\n----JBSWY3DPEHPK3PXP----2024----US';
  const records = parseAccountText(brokenPaste);
  assert.equal(records.length, 1);
  assert.equal(records[0].account_email, 'bob@gmail.com');
  assert.equal(records[0].two_factor_secret, 'JBSWY3DPEHPK3PXP');
  assert.equal(records[0].reg_year, '2024');
});

test('parseAccountText recognizes structured block with date and 新2FA', () => {
  const block = `
demo@gmail.com----Pass888----INITIALSECRETKEY1
1019----1029
新2FA----NEWSECRETKEY2345
`;
  const records = parseAccountText(block, 2026);
  assert.equal(records.length, 1);
  const rec = records[0];
  assert.equal(rec.account_email, 'demo@gmail.com');
  assert.equal(rec.password, 'Pass888');
  assert.equal(rec.two_factor_secret, 'NEWSECRETKEY2345');
  assert.equal(rec.initial_two_factor_secret, 'INITIALSECRETKEY1=======');
  assert.equal(rec.twofa_modified, true);
  assert.equal(rec.purchase_date, '2026-10-19');
  assert.equal(rec.deactivated_date, '2026-10-29');
});

test('parseAccountText batch parses multiple accounts', () => {
  const batch = `
acc1@gmail.com----passAlpha123----JBSWY3DPEHPK3PXP
acc2@gmail.com----passBeta456----rec2@mail.com----JBSWY3DPEHPK3PXP----2023----JP
acc3@openai.com----passGamma789----HXDMVJECJJWSRB3HWIZR4IFUGFTMXBOZ
`;
  const records = parseAccountText(batch);
  assert.equal(records.length, 3);
  assert.equal(records[0].account_email, 'acc1@gmail.com');
  assert.equal(records[1].account_email, 'acc2@gmail.com');
  assert.equal(records[2].account_email, 'acc3@openai.com');
});

test('parseSingleLine extracts custom group tag indicator', () => {
  const line = 'dev@gmail.com----pwd123----rec@mail.com----JBSWY3DPEHPK3PXP----[分组:开发测试]';
  const rec = parseSingleLine(line);
  assert.ok(rec);
  assert.equal(rec.account_email, 'dev@gmail.com');
  assert.equal(rec.group, '开发测试');
});

