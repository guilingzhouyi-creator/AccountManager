/**
 * Module: Documentation Contract Verifier Unit Test Suite
 * File Path: tests/docs-verify.test.ts
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { validateMarkdownContent, verifyRepositoryDocs } from '../scripts/qa/docs-verify.mjs';

const REPO_ROOT = path.resolve(import.meta.dirname, '..');

test('validateMarkdownContent rejects UTF-8 BOM and missing EOF newline', () => {
  const withBom = Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from('# Title\n', 'utf8')]);
  const bomIssues = validateMarkdownContent(path.join(REPO_ROOT, 'README.md'), withBom);
  assert.ok(bomIssues.some((msg) => msg.includes('BOM')));

  const noNewline = Buffer.from('# Title', 'utf8');
  const eofIssues = validateMarkdownContent(path.join(REPO_ROOT, 'README.md'), noNewline);
  assert.ok(eofIssues.some((msg) => msg.includes('EOF newline')));
});

test('validateMarkdownContent catches broken links, file:/// URIs, and placeholders', () => {
  const badDoc = Buffer.from(
    '# Doc\n\nSee [Missing](./does-not-exist.md) and file:///C:/secret and TODO later.\n',
    'utf8'
  );
  const issues = validateMarkdownContent(path.join(REPO_ROOT, 'docs', 'README.md'), badDoc);
  assert.ok(issues.some((msg) => msg.includes('Broken relative link')));
  assert.ok(issues.some((msg) => msg.includes('file:///')));
  assert.ok(issues.some((msg) => msg.includes('TODO/TBD/FIXME')));
});

test('verifyRepositoryDocs passes on current repository storefront and docs hub', () => {
  const res = verifyRepositoryDocs(REPO_ROOT);
  assert.deepEqual(res.errors, []);
  assert.equal(res.ok, true);
  assert.ok(res.checkedFiles >= 25);
});
