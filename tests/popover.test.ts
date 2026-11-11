import test from 'node:test';
import assert from 'node:assert/strict';
import { computePopoverPosition } from '../src/utils/popover.ts';

test('computePopoverPosition - places below trigger when ample space exists', () => {
  const layout = computePopoverPosition(
    { top: 220, bottom: 244, left: 200, right: 320 },
    { width: 1920, height: 1080 },
    { preferredPlacement: 'bottom', menuWidth: 180 }
  );
  assert.equal(layout.placement, 'bottom');
  assert.equal(layout.top, 248);
  assert.equal(layout.bottom, undefined);
  assert.equal(layout.left, 200);
  assert.ok(layout.maxHeight >= 800);
});

test('computePopoverPosition - flips to top and anchors by bottom when near bottom edge', () => {
  const layout = computePopoverPosition(
    { top: 960, bottom: 984, left: 200, right: 320 },
    { width: 1920, height: 1080 },
    { preferredPlacement: 'bottom', menuWidth: 180, estimatedHeight: 220 }
  );
  assert.equal(layout.placement, 'top');
  assert.equal(layout.top, undefined);
  assert.equal(layout.bottom, 124);
  assert.equal(layout.left, 200);
});

test('computePopoverPosition - respects top preference unless above space is insufficient', () => {
  const topOk = computePopoverPosition(
    { top: 900, bottom: 930, left: 500, right: 620 },
    { width: 1280, height: 960 },
    { preferredPlacement: 'top', menuWidth: 180, estimatedHeight: 220 }
  );
  assert.equal(topOk.placement, 'top');
  assert.equal(topOk.bottom, 64);

  const flipDown = computePopoverPosition(
    { top: 60, bottom: 90, left: 500, right: 620 },
    { width: 1280, height: 960 },
    { preferredPlacement: 'top', menuWidth: 180, estimatedHeight: 220 }
  );
  assert.equal(flipDown.placement, 'bottom');
  assert.equal(flipDown.top, 94);
});

test('computePopoverPosition - clamps horizontal left/right viewport edges', () => {
  const rightEdge = computePopoverPosition(
    { top: 120, bottom: 144, left: 1180, right: 1260 },
    { width: 1280, height: 800 },
    { preferredPlacement: 'bottom', menuWidth: 256, viewportMargin: 12 }
  );
  assert.equal(rightEdge.left, 1004);
  assert.ok(rightEdge.left + 256 <= 1280 - 12);

  const leftEdge = computePopoverPosition(
    { top: 120, bottom: 144, left: 2, right: 40 },
    { width: 1280, height: 800 },
    { preferredPlacement: 'bottom', menuWidth: 180, viewportMargin: 12 }
  );
  assert.equal(leftEdge.left, 12);
});
