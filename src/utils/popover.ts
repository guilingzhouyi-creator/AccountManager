/**
 * Module: Viewport-Aware Popover Positioning Utility
 * File Path: src/utils/popover.ts
 * Architecture Role: Presentation Layer Pure Layout Geometry Helper
 * Responsibilities:
 *   1. Compute viewport-clamped `fixed` coordinates for teleported popovers.
 *   2. Automatically flip between `top` and `bottom` placement based on space.
 *   3. Anchor top-placed popovers by viewport `bottom` to prevent height jumps.
 */

const DEFAULT_ESTIMATED_HEIGHT = 220;
const DEFAULT_GAP = 4;
const DEFAULT_VIEWPORT_MARGIN = 12;
const DEFAULT_MIN_MAX_HEIGHT = 140;

/**
 * Minimal DOM bounding rectangle coordinates required for popover placement.
 */
export interface RectLike {
  top: number;
  bottom: number;
  left: number;
  right: number;
}

/**
 * Current browser viewport dimensions used to clamp floating popovers.
 */
export interface ViewportSize {
  width: number;
  height: number;
}

/**
 * Configuration parameters controlling popover alignment, flipping, and clamping.
 */
export interface PopoverPositionOptions {
  preferredPlacement?: 'top' | 'bottom';
  menuWidth: number;
  estimatedHeight?: number;
  gap?: number;
  viewportMargin?: number;
  minMaxHeight?: number;
}

/**
 * Resolved fixed-position CSS placement values returned by computePopoverPosition.
 */
export interface PopoverLayout {
  placement: 'top' | 'bottom';
  top?: number;
  bottom?: number;
  left: number;
  maxHeight: number;
}

/**
 * Computes fixed viewport coordinates and max-height bounds for a popover
 * anchored to a trigger bounding rect.
 *
 * @param rect Trigger element viewport bounding rectangle.
 * @param viewport Current window viewport dimensions.
 * @param options Popover sizing and preferred placement options.
 * @returns Computed fixed-positioning layout and clamped maxHeight.
 */
export function computePopoverPosition(
  rect: RectLike,
  viewport: ViewportSize,
  options: PopoverPositionOptions
): PopoverLayout {
  const {
    preferredPlacement = 'bottom',
    menuWidth,
    estimatedHeight = DEFAULT_ESTIMATED_HEIGHT,
    gap = DEFAULT_GAP,
    viewportMargin = DEFAULT_VIEWPORT_MARGIN,
    minMaxHeight = DEFAULT_MIN_MAX_HEIGHT,
  } = options;

  let left = rect.left;
  const maxRight = viewport.width - viewportMargin;
  if (left + menuWidth > maxRight) {
    left = Math.max(viewportMargin, rect.right - menuWidth);
  }
  if (left + menuWidth > maxRight) {
    left = Math.max(viewportMargin, maxRight - menuWidth);
  }
  if (left < viewportMargin) {
    left = viewportMargin;
  }

  const spaceBelow = viewport.height - rect.bottom;
  const spaceAbove = rect.top;

  let placeTop = false;
  if (preferredPlacement === 'top') {
    placeTop = spaceAbove >= estimatedHeight + gap || spaceAbove >= spaceBelow;
  } else {
    placeTop = spaceBelow < estimatedHeight + gap && spaceAbove > spaceBelow;
  }

  if (placeTop) {
    const available = spaceAbove - gap - viewportMargin;
    return {
      placement: 'top',
      bottom: Math.round(viewport.height - rect.top + gap),
      left: Math.round(left),
      maxHeight: Math.max(minMaxHeight, Math.floor(available)),
    };
  }

  const available = spaceBelow - gap - viewportMargin;
  return {
    placement: 'bottom',
    top: Math.max(viewportMargin, Math.round(rect.bottom + gap)),
    left: Math.round(left),
    maxHeight: Math.max(minMaxHeight, Math.floor(available)),
  };
}
