<template>
  <div class="account-group-select-wrap" ref="rootRef">
    <!-- 徽章模式: 已设置分组 -->
    <GroupBadge
      v-if="mode !== 'button' && currentGroup"
      :name="currentGroup"
      :active="isOpen"
      :interactive="true"
      :show-arrow="true"
      size="sm"
      @click.stop="toggleMenu"
      title="点击快速更改所属分组"
    />

    <!-- 徽章模式: 未设置分组状态 -->
    <button
      v-else-if="mode !== 'button'"
      type="button"
      class="group-add-btn"
      :class="{ 'is-open': isOpen }"
      @click.stop="toggleMenu"
      title="为此账号指定分组"
    >
      <span>{{ placeholder || '+ 设置分组' }}</span>
    </button>

    <!-- 按钮触发模式 (用于批量操作栏等区域) -->
    <button
      v-else
      type="button"
      class="group-action-trigger-btn"
      :class="{ 'is-open': isOpen }"
      @click.stop="toggleMenu"
    >
      <span>{{ placeholder || '🏷️ 分配分组' }}</span>
      <span class="btn-arrow">▾</span>
    </button>

    <!-- 精致深色浮动弹出菜单 (完全取代原生系统下拉，紧凑防溢出) -->
    <transition name="popover-fade">
      <div
        v-if="isOpen"
        class="group-popover-menu"
        :class="`placement-${placement}`"
        @click.stop
      >
        <div class="popover-header">
          <span class="popover-title">分配所属分组</span>
          <button type="button" class="btn-popover-close" @click="isOpen = false">✕</button>
        </div>

        <!-- 分组较多时展示内嵌紧凑搜索条 -->
        <div v-if="existingGroups && existingGroups.length > 4" class="popover-search">
          <input
            type="text"
            v-model="searchKeyword"
            placeholder="搜索分组..."
            class="popover-search-input"
            @click.stop
          />
        </div>

        <div class="popover-body">
          <!-- 设为未分组选项 (仅在已分配时提供，或按钮模式下提供批量清空) -->
          <div
            v-if="currentGroup || mode === 'button'"
            class="popover-item item-ungroup"
            @click="handleSelectGroup('')"
          >
            <span class="item-icon">📂</span>
            <span class="item-label">{{ mode === 'button' ? '设为未分组 (清空所选)' : '设为未分组' }}</span>
          </div>

          <!-- 分组选择列表 -->
          <template v-if="filteredGroups.length > 0">
            <div
              v-for="g in filteredGroups"
              :key="g"
              class="popover-item"
              :class="{ 'is-active': g === currentGroup }"
              @click="handleSelectGroup(g)"
            >
              <span class="item-color-dot" :style="{ backgroundColor: getGroupTheme(g).dot }"></span>
              <span class="item-label" :title="g">{{ g }}</span>
              <span v-if="g === currentGroup" class="item-check">✓</span>
            </div>
          </template>
          <div v-else-if="searchKeyword" class="popover-no-match">
            无匹配分组
          </div>

          <!-- 尚无可用分组提示 -->
          <div v-else class="popover-empty">
            <div class="empty-tip">暂无可用分组</div>
            <button
              type="button"
              class="btn-goto-manager"
              @click="handleOpenManager"
            >
              ⚙️ 管理中心
            </button>
          </div>
        </div>
      </div>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import GroupBadge from './GroupBadge.vue';
import { getGroupTheme } from '../utils/groupColor';

const props = withDefaults(
  defineProps<{
    currentGroup?: string;
    existingGroups?: string[];
    mode?: 'badge' | 'button';
    placeholder?: string;
    placement?: 'bottom' | 'top';
  }>(),
  {
    currentGroup: '',
    existingGroups: () => [],
    mode: 'badge',
    placeholder: '',
    placement: 'bottom',
  }
);

const emit = defineEmits<{
  (e: 'change', newGroup: string): void;
  (e: 'open-manager'): void;
}>();

const rootRef = ref<HTMLElement | null>(null);
const isOpen = ref(false);
const searchKeyword = ref('');

const filteredGroups = computed(() => {
  if (!props.existingGroups) return [];
  if (!searchKeyword.value.trim()) return props.existingGroups;
  const kw = searchKeyword.value.trim().toLowerCase();
  return props.existingGroups.filter((g) => g.toLowerCase().includes(kw));
});

function toggleMenu() {
  isOpen.value = !isOpen.value;
  if (!isOpen.value) {
    searchKeyword.value = '';
  }
}

function handleSelectGroup(group: string) {
  isOpen.value = false;
  searchKeyword.value = '';
  if (group !== props.currentGroup) {
    emit('change', group);
  }
}

function handleOpenManager() {
  isOpen.value = false;
  searchKeyword.value = '';
  emit('open-manager');
}

function handleClickOutside(event: MouseEvent) {
  if (rootRef.value && !rootRef.value.contains(event.target as Node)) {
    isOpen.value = false;
    searchKeyword.value = '';
  }
}

onMounted(() => {
  window.addEventListener('click', handleClickOutside);
});

onUnmounted(() => {
  window.removeEventListener('click', handleClickOutside);
});
</script>

<style scoped>
.account-group-select-wrap {
  position: relative;
  display: inline-block;
}

/* 未设置分组按钮 */
.group-add-btn {
  background: rgba(255, 255, 255, 0.04);
  border: 1px dashed #475569;
  color: #94a3b8;
  padding: 2px 8px;
  border-radius: 6px;
  font-size: 0.72rem;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
}
.group-add-btn:hover,
.group-add-btn.is-open {
  border-color: #38bdf8;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
  box-shadow: 0 0 8px rgba(56, 189, 248, 0.15);
}

/* 按钮触发模式 (批量操作栏) */
.group-action-trigger-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  background: #1e293b;
  border: 1px solid #334155;
  color: #f1f5f9;
  padding: 5px 12px;
  border-radius: 6px;
  font-size: 0.82rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
}
.group-action-trigger-btn:hover,
.group-action-trigger-btn.is-open {
  border-color: #38bdf8;
  background: #0f172a;
  box-shadow: 0 0 8px rgba(56, 189, 248, 0.2);
}

.btn-arrow {
  font-size: 0.68rem;
  opacity: 0.7;
  transition: transform 0.15s ease;
}
.group-action-trigger-btn.is-open .btn-arrow {
  transform: rotate(180deg);
}

/* 深色浮动弹出菜单 - 紧凑宽度与限高滚动栏 */
.group-popover-menu {
  position: absolute;
  top: calc(100% + 4px);
  left: 0;
  z-index: 1200;
  width: 145px;
  max-width: 160px;
  background: #0f172a;
  border: 1px solid rgba(51, 65, 85, 0.7);
  border-radius: 8px;
  box-shadow: 0 10px 25px rgba(0, 0, 0, 0.6), 0 0 1px rgba(255, 255, 255, 0.1);
  overflow: hidden;
  backdrop-filter: blur(8px);
}

.group-popover-menu.placement-top {
  top: auto;
  bottom: calc(100% + 4px);
  box-shadow: 0 -10px 25px rgba(0, 0, 0, 0.6), 0 0 1px rgba(255, 255, 255, 0.1);
}

.popover-header {
  padding: 5px 8px;
  background: rgba(255, 255, 255, 0.03);
  border-bottom: 1px solid rgba(51, 65, 85, 0.6);
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.popover-title {
  font-size: 0.72rem;
  font-weight: 600;
  color: #94a3b8;
}

.btn-popover-close {
  background: none;
  border: none;
  color: #64748b;
  font-size: 0.72rem;
  cursor: pointer;
  padding: 0 2px;
  line-height: 1;
}
.btn-popover-close:hover {
  color: #f1f5f9;
}

.popover-search {
  padding: 4px 6px;
  border-bottom: 1px solid rgba(51, 65, 85, 0.5);
  background: rgba(15, 23, 42, 0.6);
}

.popover-search-input {
  width: 100%;
  background: rgba(0, 0, 0, 0.35);
  border: 1px solid rgba(51, 65, 85, 0.6);
  border-radius: 4px;
  padding: 3px 6px;
  font-size: 0.72rem;
  color: #f8fafc;
  box-sizing: border-box;
}
.popover-search-input:focus {
  border-color: #38bdf8;
  outline: none;
}

.popover-body {
  padding: 3px;
  max-height: 160px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.popover-body::-webkit-scrollbar {
  width: 4px;
}
.popover-body::-webkit-scrollbar-thumb {
  background: rgba(148, 163, 184, 0.3);
  border-radius: 2px;
}
.popover-body::-webkit-scrollbar-thumb:hover {
  background: rgba(56, 189, 248, 0.6);
}

.popover-item {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 7px;
  border-radius: 4px;
  font-size: 0.76rem;
  color: #cbd5e1;
  cursor: pointer;
  transition: all 0.12s ease;
}
.popover-item:hover {
  background: rgba(56, 189, 248, 0.14);
  color: #38bdf8;
}

.popover-item.is-active {
  background: rgba(56, 189, 248, 0.18);
  color: #38bdf8;
  font-weight: 600;
}

.item-color-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}

.item-icon {
  font-size: 0.75rem;
}

.item-label {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-check {
  font-size: 0.74rem;
  font-weight: bold;
  color: #34d399;
}

.item-ungroup {
  color: #94a3b8;
  border-bottom: 1px dashed rgba(51, 65, 85, 0.5);
  margin-bottom: 2px;
  padding-bottom: 4px;
}
.item-ungroup:hover {
  background: rgba(244, 63, 94, 0.12);
  color: #fb7185;
}

.popover-no-match {
  padding: 10px;
  text-align: center;
  font-size: 0.72rem;
  color: #64748b;
}

.popover-empty {
  padding: 8px 6px;
  text-align: center;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.empty-tip {
  font-size: 0.72rem;
  color: #64748b;
}

.btn-goto-manager {
  background: rgba(56, 189, 248, 0.1);
  border: 1px solid rgba(56, 189, 248, 0.3);
  color: #38bdf8;
  font-size: 0.72rem;
  padding: 3px 6px;
  border-radius: 4px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.btn-goto-manager:hover {
  background: #0284c7;
  color: #fff;
}

/* 动效 */
.popover-fade-enter-active,
.popover-fade-leave-active {
  transition: opacity 0.15s ease, transform 0.15s ease;
}
.popover-fade-enter-from,
.popover-fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}
</style>
