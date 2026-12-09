<template>
  <section class="toolbar-sub">
    <!-- 自定义分组筛选 -->
    <div class="filter-group">
      <span class="filter-label">分组:</span>
      <div class="chip-group">
        <button
          type="button"
          class="chip-btn"
          :class="{ active: selectedGroup === 'ALL' }"
          @click="$emit('update:selectedGroup', 'ALL')"
        >
          全部分组
          <span class="chip-count">{{ totalCount }}</span>
        </button>
        <GroupBadge
          v-if="ungroupedCount > 0"
          name="未分组"
          :is-ungrouped="true"
          :count="ungroupedCount"
          :active="selectedGroup === '__UNGROUPED__'"
          :interactive="true"
          size="md"
          @click="$emit('update:selectedGroup', '__UNGROUPED__')"
        />
        <GroupBadge
          v-for="grp in customGroups"
          :key="grp.name"
          :name="grp.name"
          :count="grp.count"
          :active="selectedGroup === grp.name"
          :interactive="true"
          size="md"
          @click="$emit('update:selectedGroup', grp.name)"
        />
        <button
          type="button"
          class="chip-btn btn-manage-groups"
          @click="$emit('open-group-manager')"
          title="打开分组管理中心（新建、改名、解散分组）"
        >
          ⚙️ 管理分组
        </button>
      </div>
    </div>

    <!-- 使用状态筛选 -->
    <div class="filter-group">
      <span class="filter-label">状态:</span>
      <div class="chip-group">
        <button
          v-for="s in statusTabs"
          :key="s.value"
          type="button"
          class="chip-btn"
          :class="{ active: selectedStatus === s.value }"
          @click="$emit('update:selectedStatus', s.value)"
        >
          {{ s.label }}
        </button>
      </div>
    </div>

    <!-- OAuth 认证状态筛选 -->
    <div class="filter-group">
      <span class="filter-label">OAuth:</span>
      <div class="chip-group">
        <button
          type="button"
          class="chip-btn"
          :class="{ active: selectedOauthFilter === 'ALL' }"
          @click="$emit('update:selectedOauthFilter', 'ALL')"
        >
          全部
          <span class="chip-count">{{ totalCount }}</span>
        </button>
        <button
          type="button"
          class="chip-btn chip-oauth unauth"
          :class="{ active: selectedOauthFilter === 'UNAUTH' }"
          @click="$emit('update:selectedOauthFilter', 'UNAUTH')"
          title="筛选尚未完成 Agy OAuth 认证的账号"
        >
          ⚪ 待认证
          <span class="chip-count">{{ unauthOauthCount }}</span>
        </button>
        <button
          type="button"
          class="chip-btn chip-oauth authed"
          :class="{ active: selectedOauthFilter === 'AUTHED' }"
          @click="$emit('update:selectedOauthFilter', 'AUTHED')"
          title="筛选已完成 Agy OAuth 认证的账号"
        >
          🛡️ 已认证
          <span class="chip-count">{{ authedOauthCount }}</span>
        </button>
      </div>
    </div>

    <!-- 排序方式选择器 -->
    <div class="filter-group sort-filter-group" ref="sortDropdownRef">
      <span class="filter-label">排序:</span>
      <div class="custom-sort-dropdown">
        <button
          type="button"
          class="sort-trigger-btn"
          :class="{ 'is-open': isSortMenuOpen }"
          @click.stop="isSortMenuOpen = !isSortMenuOpen"
          title="切换账号排列顺序"
        >
          <span class="sort-icon">{{ currentSortOption.icon }}</span>
          <span class="sort-text">{{ currentSortOption.label }}</span>
          <span class="sort-caret">▾</span>
        </button>

        <Teleport to="body">
          <transition name="popover-fade">
            <div
              v-if="isSortMenuOpen"
              ref="sortMenuRef"
              class="sort-popover-menu"
              :style="sortMenuStyle"
              @click.stop
            >
              <div class="sort-popover-header">
                <span>选择列表排序规则</span>
                <button
                  type="button"
                  class="btn-popover-close"
                  @click="isSortMenuOpen = false"
                >
                  ✕
                </button>
              </div>
              <div class="sort-popover-body">
                <div
                  v-for="opt in SORT_OPTIONS"
                  :key="opt.value"
                  class="sort-popover-item"
                  :class="{ 'is-active': selectedSortMode === opt.value }"
                  @click="selectSortMode(opt.value)"
                >
                  <span class="opt-icon">{{ opt.icon }}</span>
                  <span class="opt-label">{{ opt.label }}</span>
                  <span v-if="selectedSortMode === opt.value" class="opt-check">✓</span>
                </div>
              </div>
            </div>
          </transition>
        </Teleport>
      </div>
    </div>

    <!-- 3 种视图模式切换 -->
    <div class="view-mode-selector">
      <button
        type="button"
        class="view-btn"
        :class="{ active: viewMode === 'compact' }"
        @click="$emit('view-change', 'compact')"
        title="紧凑卡片视图"
      >
        🗂️ 紧凑卡片
      </button>
      <button
        type="button"
        class="view-btn"
        :class="{ active: viewMode === 'full' }"
        @click="$emit('view-change', 'full')"
        title="完整详细卡片视图"
      >
        📑 完整卡片
      </button>
      <button
        type="button"
        class="view-btn"
        :class="{ active: viewMode === 'table' }"
        @click="$emit('view-change', 'table')"
        title="密集表格视图"
      >
        📊 密集表格
      </button>
    </div>
  </section>
</template>

<script setup lang="ts">
import { ref, watch, nextTick, onMounted, onUnmounted } from 'vue';
import type { SortMode, ViewMode } from '../types';
import { SORT_OPTIONS, type SortOption } from '../utils/sort';
import { computePopoverPosition } from '../utils/popover';
import GroupBadge from './GroupBadge.vue';

export interface GroupCountItem {
  name: string;
  count: number;
}

defineProps<{
  totalCount: number;
  ungroupedCount: number;
  customGroups: GroupCountItem[];
  selectedGroup: string;
  selectedStatus: string;
  selectedOauthFilter: 'ALL' | 'UNAUTH' | 'AUTHED';
  authedOauthCount: number;
  unauthOauthCount: number;
  selectedSortMode: SortMode;
  currentSortOption: SortOption;
  viewMode: ViewMode;
}>();

const emit = defineEmits<{
  (e: 'update:selectedGroup', group: string): void;
  (e: 'update:selectedStatus', status: string): void;
  (e: 'update:selectedOauthFilter', val: 'ALL' | 'UNAUTH' | 'AUTHED'): void;
  (e: 'sort-change', mode: SortMode): void;
  (e: 'view-change', mode: ViewMode): void;
  (e: 'open-group-manager'): void;
}>();

const statusTabs = [
  { label: '全部状态', value: 'ALL' },
  { label: '使用中', value: 'ACTIVE' },
  { label: '已停用', value: 'DEACTIVATED' },
];

const isSortMenuOpen = ref(false);
const sortDropdownRef = ref<HTMLElement | null>(null);
const sortMenuRef = ref<HTMLElement | null>(null);
const sortMenuStyle = ref<Record<string, string>>({});

function selectSortMode(mode: SortMode) {
  emit('sort-change', mode);
  isSortMenuOpen.value = false;
}

function updateSortMenuPosition() {
  if (!sortDropdownRef.value) return;
  const trigger = sortDropdownRef.value.querySelector('.sort-trigger-btn') || sortDropdownRef.value;
  const rect = trigger.getBoundingClientRect();
  if (rect.width === 0 && rect.height === 0) return;

  const menuWidth = sortMenuRef.value?.offsetWidth || 256;
  const layout = computePopoverPosition(
    rect,
    { width: window.innerWidth, height: window.innerHeight },
    {
      preferredPlacement: 'bottom',
      menuWidth,
      estimatedHeight: sortMenuRef.value?.offsetHeight || 280,
      gap: 6,
      viewportMargin: 12,
      minMaxHeight: 160,
    }
  );

  const style: Record<string, string> = {
    position: 'fixed',
    left: `${layout.left}px`,
    maxHeight: `${layout.maxHeight}px`,
    zIndex: '10050',
  };
  if (layout.placement === 'top' && layout.bottom !== undefined) {
    style.bottom = `${layout.bottom}px`;
    style.top = 'auto';
  } else if (layout.top !== undefined) {
    style.top = `${layout.top}px`;
    style.bottom = 'auto';
  }
  sortMenuStyle.value = style;
}

watch(isSortMenuOpen, (open) => {
  if (open) {
    updateSortMenuPosition();
    nextTick(() => {
      updateSortMenuPosition();
    });
  }
});

function handleSortScrollOrResize() {
  if (!isSortMenuOpen.value || !sortDropdownRef.value) return;
  const rect = sortDropdownRef.value.getBoundingClientRect();
  if (rect.bottom < 0 || rect.top > window.innerHeight) {
    isSortMenuOpen.value = false;
    return;
  }
  updateSortMenuPosition();
}

function handleClickOutside(e: Event) {
  if (!isSortMenuOpen.value) return;
  const target = e.target as Node | null;
  if (!target) return;
  if (
    (!sortDropdownRef.value || !sortDropdownRef.value.contains(target)) &&
    (!sortMenuRef.value || !sortMenuRef.value.contains(target))
  ) {
    isSortMenuOpen.value = false;
  }
}

function handleEscape(e: KeyboardEvent) {
  if (e.key === 'Escape' && isSortMenuOpen.value && !e.defaultPrevented) {
    isSortMenuOpen.value = false;
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', handleClickOutside, true);
  window.addEventListener('click', handleClickOutside, true);
  window.addEventListener('scroll', handleSortScrollOrResize, true);
  window.addEventListener('resize', handleSortScrollOrResize);
  window.addEventListener('keydown', handleEscape);
});

onUnmounted(() => {
  window.removeEventListener('pointerdown', handleClickOutside, true);
  window.removeEventListener('click', handleClickOutside, true);
  window.removeEventListener('scroll', handleSortScrollOrResize, true);
  window.removeEventListener('resize', handleSortScrollOrResize);
  window.removeEventListener('keydown', handleEscape);
});
</script>

<style scoped>
.toolbar-sub {
  background: rgba(15, 23, 42, 0.4);
  border-bottom: 1px solid var(--border-color, #334155);
  padding: 8px 16px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px 14px;
  flex-wrap: wrap;
}

.filter-group {
  display: flex;
  align-items: center;
  gap: 8px;
}
.filter-label {
  font-size: 0.75rem;
  color: #64748b;
  font-weight: 600;
  flex-shrink: 0;
  white-space: nowrap;
}
.chip-group {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
}
.chip-btn {
  background: none;
  border: 1px solid transparent;
  color: #94a3b8;
  font-size: 0.75rem;
  padding: 3px 8px;
  border-radius: 6px;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
}
.chip-btn.active {
  background: rgba(56, 189, 248, 0.12);
  border-color: rgba(56, 189, 248, 0.35);
  color: #38bdf8;
  font-weight: 600;
}
.chip-oauth.unauth.active {
  background: rgba(248, 250, 252, 0.12);
  border-color: rgba(248, 250, 252, 0.4);
  color: #f8fafc;
}
.chip-oauth.authed.active {
  background: rgba(52, 211, 153, 0.14);
  border-color: rgba(52, 211, 153, 0.45);
  color: #34d399;
}
.chip-count {
  font-size: 0.65rem;
  background: rgba(255, 255, 255, 0.08);
  padding: 0 4px;
  border-radius: 999px;
}

.btn-manage-groups {
  border: 1px dashed #475569 !important;
  color: #38bdf8 !important;
  font-weight: 500;
}
.btn-manage-groups:hover {
  background: rgba(56, 189, 248, 0.15) !important;
  border-color: #38bdf8 !important;
}

.view-mode-selector {
  display: flex;
  background: rgba(15, 23, 42, 0.7);
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  padding: 2px;
  gap: 2px;
}
.view-btn {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 0.75rem;
  padding: 5px 10px;
  border-radius: 6px;
  cursor: pointer;
  transition: all 0.15s;
}
.view-btn.active {
  background: rgba(56, 189, 248, 0.18);
  color: #38bdf8;
  font-weight: 600;
}

/* 排序下拉框 */
.sort-filter-group {
  position: relative;
}

.custom-sort-dropdown {
  position: relative;
  display: inline-block;
}

.sort-trigger-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  padding: 4px 10px;
  border-radius: 6px;
  font-size: 0.8rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
}

.sort-trigger-btn:hover,
.sort-trigger-btn.is-open {
  border-color: #38bdf8;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
  box-shadow: 0 0 8px rgba(56, 189, 248, 0.15);
}

.sort-icon {
  font-size: 0.82rem;
}

.sort-caret {
  font-size: 0.68rem;
  opacity: 0.7;
  transition: transform 0.15s ease;
}

.sort-trigger-btn.is-open .sort-caret {
  transform: rotate(180deg);
}

.sort-popover-menu {
  position: fixed;
  z-index: 10050;
  width: 256px;
  display: flex;
  flex-direction: column;
  background: #0f172a;
  border: 1px solid rgba(56, 189, 248, 0.28);
  border-radius: 8px;
  box-shadow: 0 12px 28px rgba(0, 0, 0, 0.75), 0 0 1px rgba(56, 189, 248, 0.4);
  overflow: hidden;
  backdrop-filter: blur(8px);
}

.popover-fade-enter-active,
.popover-fade-leave-active {
  transition: opacity 0.15s ease, transform 0.15s ease;
}
.popover-fade-enter-from,
.popover-fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

.sort-popover-header {
  flex-shrink: 0;
  padding: 7px 10px;
  background: rgba(255, 255, 255, 0.03);
  border-bottom: 1px solid rgba(51, 65, 85, 0.6);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 0.72rem;
  font-weight: 600;
  color: #94a3b8;
}

.btn-popover-close {
  background: transparent;
  border: none;
  color: #94a3b8;
  font-size: 0.85rem;
  line-height: 1;
  padding: 2px 5px;
  border-radius: 4px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s ease;
}

.btn-popover-close:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #f8fafc;
}

.sort-popover-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 5px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.sort-popover-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border-radius: 6px;
  font-size: 0.78rem;
  color: #cbd5e1;
  cursor: pointer;
  transition: all 0.12s ease;
}

.sort-popover-item:hover {
  background: rgba(56, 189, 248, 0.14);
  color: #38bdf8;
}

.sort-popover-item.is-active {
  background: rgba(56, 189, 248, 0.18);
  color: #38bdf8;
  font-weight: 600;
}

.opt-icon {
  font-size: 0.82rem;
  flex-shrink: 0;
}

.opt-label {
  flex: 1;
  white-space: nowrap;
}

.opt-check {
  font-size: 0.82rem;
  font-weight: bold;
  color: #34d399;
  margin-left: 6px;
  flex-shrink: 0;
}
</style>
