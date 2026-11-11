import test from 'node:test';
import assert from 'node:assert/strict';
import {
  computeInvertedSelection,
  computeRangeSelection,
  pruneSelectedIds,
  countHiddenSelected,
} from '../src/utils/selection.ts';

test('computeInvertedSelection - flips selection against visible IDs', () => {
  const visible = ['id-1', 'id-2', 'id-3', 'id-4', 'id-5'];

  // Case 1: Invert when nothing is selected -> all visible selected
  const emptySel = new Set<string>();
  const res1 = computeInvertedSelection(emptySel, visible);
  assert.equal(res1.size, 5);
  for (const id of visible) {
    assert.equal(res1.has(id), true);
  }

  // Case 2: Invert when all visible are selected -> 0 selected
  const fullSel = new Set<string>(visible);
  const res2 = computeInvertedSelection(fullSel, visible);
  assert.equal(res2.size, 0);

  // Case 3: Invert partial selection -> toggles exactly
  const partialSel = new Set<string>(['id-1', 'id-3']);
  const res3 = computeInvertedSelection(partialSel, visible);
  assert.equal(res3.size, 3);
  assert.equal(res3.has('id-1'), false);
  assert.equal(res3.has('id-2'), true);
  assert.equal(res3.has('id-3'), false);
  assert.equal(res3.has('id-4'), true);
  assert.equal(res3.has('id-5'), true);

  // Case 4: Preserves selection of items that are not in visible list
  const selWithHidden = new Set<string>(['id-1', 'hidden-1']);
  const res4 = computeInvertedSelection(selWithHidden, visible);
  assert.equal(res4.has('hidden-1'), true);
  assert.equal(res4.has('id-1'), false);
  assert.equal(res4.has('id-2'), true);
});

test('computeRangeSelection - calculates contiguous slices for Shift-click', () => {
  const allIds = ['acc-0', 'acc-1', 'acc-2', 'acc-3', 'acc-4', 'acc-5'];

  // Case 1: Initial click without prior anchor (lastIndex = null)
  const res1 = computeRangeSelection(allIds, null, 2);
  assert.deepEqual(res1.rangeIds, ['acc-2']);
  assert.equal(res1.newLastIndex, 2);

  // Case 2: Click on same index
  const res2 = computeRangeSelection(allIds, 2, 2);
  assert.deepEqual(res2.rangeIds, ['acc-2']);
  assert.equal(res2.newLastIndex, 2);

  // Case 3: Forward range selection (2 -> 4)
  const res3 = computeRangeSelection(allIds, 2, 4);
  assert.deepEqual(res3.rangeIds, ['acc-2', 'acc-3', 'acc-4']);
  assert.equal(res3.newLastIndex, 4);

  // Case 4: Backward range selection (4 -> 1)
  const res4 = computeRangeSelection(allIds, 4, 1);
  assert.deepEqual(res4.rangeIds, ['acc-1', 'acc-2', 'acc-3', 'acc-4']);
  assert.equal(res4.newLastIndex, 1);

  // Case 5: Out of bounds index
  const res5 = computeRangeSelection(allIds, 1, 99);
  assert.deepEqual(res5.rangeIds, []);
});

test('pruneSelectedIds - removes stale or deleted account IDs', () => {
  const selected = new Set<string>(['id-1', 'deleted-a', 'id-3', 'deleted-b']);
  const pruned = pruneSelectedIds(selected, ['id-1', 'id-2', 'id-3']);
  assert.deepEqual(Array.from(pruned), ['id-1', 'id-3']);

  const empty = pruneSelectedIds(new Set(), ['id-1']);
  assert.equal(empty.size, 0);
});

test('countHiddenSelected - counts selected IDs excluded by active filter', () => {
  const selected = new Set<string>(['id-1', 'hidden-1', 'hidden-2']);
  assert.equal(countHiddenSelected(selected, ['id-1', 'id-2']), 2);
  assert.equal(countHiddenSelected(selected, ['id-1', 'hidden-1', 'hidden-2']), 0);
  assert.equal(countHiddenSelected(new Set(), ['id-1']), 0);
});
