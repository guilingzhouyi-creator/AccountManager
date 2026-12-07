/**
 * Module: Version Tracking & Collision Detection Test Suite
 * File Path: tests/version-tracker.test.ts
 * Architecture Role: Verification & Regression Test Suite
 * Dependencies & Triggers:
 *   - Executed via `npm test` using Node.js built-in test runner (`node:test`).
 *   - Tests `scripts/version-tracker.mjs`.
 * Responsibilities:
 *   - Assert semver arithmetic: patch, minor, major bumping logic.
 *   - Assert version collision detection against historical manifests and tags.
 *   - Assert warning message formatting.
 * Exit Semantics & Design Rationale:
 *   - Non-zero on assertion failure to guard quality gate.
 *   - Agent Quick Reference:
 *     - Runner: `node --experimental-strip-types --test tests/version-tracker.test.ts`
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import {
  computeNextVersion,
  checkVersionOverlap,
  formatOverlapWarning,
  getAppVersion,
} from '../scripts/build/version-tracker.mjs';

test('computeNextVersion correctly calculates patch, minor and major bumps', () => {
  assert.equal(computeNextVersion('0.1.0', 'patch'), '0.1.1');
  assert.equal(computeNextVersion('0.1.1', 'patch'), '0.1.2');
  assert.equal(computeNextVersion('0.1.9', 'patch'), '0.1.10');
  assert.equal(computeNextVersion('0.1.0', 'minor'), '0.2.0');
  assert.equal(computeNextVersion('0.2.5', 'minor'), '0.3.0');
  assert.equal(computeNextVersion('0.1.0', 'major'), '1.0.0');
  assert.equal(computeNextVersion('1.2.3', 'major'), '2.0.0');
});

test('checkVersionOverlap detects collision when querying existing release version', () => {
  // Version 0.1.0 is already recorded in dist-release/windows/RELEASE_INFO.json and git tags
  const report = checkVersionOverlap('windows', '0.1.0');
  assert.equal(report.hasOverlap, true);
  assert.ok(report.conflicts.length > 0);
  assert.equal(report.recommendedNextVersion, '0.1.1');
});

test('checkVersionOverlap returns clean status for a non-overlapping future version', () => {
  const futureVer = '99.99.99';
  const report = checkVersionOverlap('windows', futureVer);
  assert.equal(report.hasOverlap, false);
  assert.equal(report.conflicts.length, 0);
});

test('formatOverlapWarning produces actionable formatted advisory', () => {
  const report = checkVersionOverlap('windows', '0.1.0');
  const formatted = formatOverlapWarning(report);
  assert.ok(formatted.includes('版本追踪系统预警'));
  assert.ok(formatted.includes('Version Collision Detected'));
  assert.ok(formatted.includes('npm run version:bump'));
  assert.ok(formatted.includes('--allow-overlap'));
});

test('getAppVersion returns a non-empty semantic version string', () => {
  const ver = getAppVersion();
  assert.match(ver, /^\d+\.\d+\.\d+/);
});
