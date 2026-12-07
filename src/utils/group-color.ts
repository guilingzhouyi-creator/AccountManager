/**
 * Module: Deterministic Group Color & Visual Theming Palette
 * File Path: src/utils/group-color.ts
 * Architecture Role: Presentation Utility & Visual Tag Styling
 * Dependencies & Triggers:
 *   - Consumed by `GroupBadge.vue`, `AccountGroupSelect.vue`, and table row renderers.
 * Responsibilities:
 *   - Deterministically map account group strings to dark-theme palette colors via hashing.
 *   - Generate CSS style declarations for inline active/hover badges.
 * Exit Semantics & Design Rationale:
 *   - Pure deterministic hash function: guarantees identical group colors across UI re-renders.
 *   - Human-Recoverable Operations Protocol:
 *     - Blank Group Names: Seamlessly maps to default neutral slate theme.
 *   - Agent Quick Reference:
 *     - Primary exports: `getGroupTheme()`, `getGroupBadgeStyle()`, `GroupTheme`
 */

/**
 * Visual styling theme parameters for account group tag rendering.
 */
export interface GroupTheme {
  bg: string;
  border: string;
  text: string;
  hoverBg: string;
  hoverBorder: string;
  shadow: string;
  dot: string;
}

const GROUP_PALETTES: GroupTheme[] = [
  // 1. 蔚蓝 (Blue)
  {
    bg: 'rgba(59, 130, 246, 0.15)',
    border: 'rgba(96, 165, 250, 0.35)',
    text: '#60a5fa',
    hoverBg: 'rgba(59, 130, 246, 0.28)',
    hoverBorder: 'rgba(96, 165, 250, 0.65)',
    shadow: 'rgba(59, 130, 246, 0.3)',
    dot: '#3b82f6',
  },
  // 2. 翡翠绿 (Emerald)
  {
    bg: 'rgba(16, 185, 129, 0.15)',
    border: 'rgba(52, 211, 153, 0.35)',
    text: '#34d399',
    hoverBg: 'rgba(16, 185, 129, 0.28)',
    hoverBorder: 'rgba(52, 211, 153, 0.65)',
    shadow: 'rgba(16, 185, 129, 0.3)',
    dot: '#10b981',
  },
  // 3. 琥珀金 (Amber)
  {
    bg: 'rgba(245, 158, 11, 0.15)',
    border: 'rgba(251, 191, 36, 0.35)',
    text: '#fbbf24',
    hoverBg: 'rgba(245, 158, 11, 0.28)',
    hoverBorder: 'rgba(251, 191, 36, 0.65)',
    shadow: 'rgba(245, 158, 11, 0.3)',
    dot: '#f59e0b',
  },
  // 4. 紫罗兰 (Violet)
  {
    bg: 'rgba(168, 85, 247, 0.15)',
    border: 'rgba(192, 132, 252, 0.35)',
    text: '#c084fc',
    hoverBg: 'rgba(168, 85, 247, 0.28)',
    hoverBorder: 'rgba(192, 132, 252, 0.65)',
    shadow: 'rgba(168, 85, 247, 0.3)',
    dot: '#a855f7',
  },
  // 5. 玫瑰红 (Rose)
  {
    bg: 'rgba(244, 63, 94, 0.15)',
    border: 'rgba(251, 113, 133, 0.35)',
    text: '#fb7185',
    hoverBg: 'rgba(244, 63, 94, 0.28)',
    hoverBorder: 'rgba(251, 113, 133, 0.65)',
    shadow: 'rgba(244, 63, 94, 0.3)',
    dot: '#f43f5e',
  },
  // 6. 青碧 (Cyan)
  {
    bg: 'rgba(6, 182, 212, 0.15)',
    border: 'rgba(34, 211, 238, 0.35)',
    text: '#22d3ee',
    hoverBg: 'rgba(6, 182, 212, 0.28)',
    hoverBorder: 'rgba(34, 211, 238, 0.65)',
    shadow: 'rgba(6, 182, 212, 0.3)',
    dot: '#06b6d4',
  },
  // 7. 洋红 (Fuchsia)
  {
    bg: 'rgba(217, 70, 239, 0.15)',
    border: 'rgba(232, 121, 249, 0.35)',
    text: '#e879f9',
    hoverBg: 'rgba(217, 70, 239, 0.28)',
    hoverBorder: 'rgba(232, 121, 249, 0.65)',
    shadow: 'rgba(217, 70, 239, 0.3)',
    dot: '#d946ef',
  },
  // 8. 柠青 (Lime)
  {
    bg: 'rgba(132, 204, 22, 0.15)',
    border: 'rgba(163, 230, 53, 0.35)',
    text: '#a3e635',
    hoverBg: 'rgba(132, 204, 22, 0.28)',
    hoverBorder: 'rgba(163, 230, 53, 0.65)',
    shadow: 'rgba(132, 204, 22, 0.3)',
    dot: '#84cc16',
  },
  // 9. 暖橙 (Orange)
  {
    bg: 'rgba(249, 115, 22, 0.15)',
    border: 'rgba(251, 146, 60, 0.35)',
    text: '#fb923c',
    hoverBg: 'rgba(249, 115, 22, 0.28)',
    hoverBorder: 'rgba(251, 146, 60, 0.65)',
    shadow: 'rgba(249, 115, 22, 0.3)',
    dot: '#f97316',
  },
  // 10. 靛蓝 (Indigo)
  {
    bg: 'rgba(99, 102, 241, 0.15)',
    border: 'rgba(129, 140, 248, 0.35)',
    text: '#818cf8',
    hoverBg: 'rgba(99, 102, 241, 0.28)',
    hoverBorder: 'rgba(129, 140, 248, 0.65)',
    shadow: 'rgba(99, 102, 241, 0.3)',
    dot: '#6366f1',
  },
];

const DEFAULT_THEME: GroupTheme = {
  bg: 'rgba(148, 163, 184, 0.12)',
  border: 'rgba(148, 163, 184, 0.3)',
  text: '#94a3b8',
  hoverBg: 'rgba(148, 163, 184, 0.22)',
  hoverBorder: 'rgba(148, 163, 184, 0.5)',
  shadow: 'rgba(148, 163, 184, 0.2)',
  dot: '#94a3b8',
};

function hashString(str: string): number {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    hash = (hash << 5) - hash + str.charCodeAt(i);
    hash |= 0;
  }
  return Math.abs(hash);
}

/**
 * 根据分组名确定性地映射专属深色主题配色（相同组名在全应用保持严格一致）
 */
export function getGroupTheme(groupName?: string): GroupTheme {
  const name = (groupName || '').trim().toLowerCase();
  if (!name) return DEFAULT_THEME;
  const index = hashString(name) % GROUP_PALETTES.length;
  return GROUP_PALETTES[index];
}

/**
 * 快速生成适用于 style 绑定的 CSS 对象
 */
export function getGroupBadgeStyle(groupName?: string, isActive?: boolean): Record<string, string> {
  const theme = getGroupTheme(groupName);
  return {
    backgroundColor: isActive ? theme.hoverBg : theme.bg,
    borderColor: isActive ? theme.hoverBorder : theme.border,
    color: theme.text,
    boxShadow: isActive ? `0 0 10px ${theme.shadow}` : 'none',
  };
}
