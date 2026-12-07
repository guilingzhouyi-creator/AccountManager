<template>
  <component
    :is="interactive ? 'button' : 'span'"
    :type="interactive ? 'button' : undefined"
    class="group-badge"
    :class="[
      `size-${size}`,
      {
        'is-interactive': interactive,
        'is-active': active,
        'is-ungrouped': isUngrouped || !name,
      },
    ]"
    :style="badgeStyle"
    @click="handleClick"
  >
    <span v-if="showIcon" class="badge-icon">{{ icon || (isUngrouped || !name ? '📂' : '🏷️') }}</span>
    <span class="badge-name" :title="displayName">{{ displayName }}</span>
    <span v-if="count !== undefined" class="badge-count">{{ count }}</span>
    <span v-if="showArrow" class="badge-arrow">▾</span>
  </component>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { getGroupBadgeStyle } from '../utils/group-color';

const props = withDefaults(
  defineProps<{
    name?: string;
    count?: number;
    active?: boolean;
    interactive?: boolean;
    size?: 'sm' | 'md';
    showIcon?: boolean;
    icon?: string;
    showArrow?: boolean;
    isUngrouped?: boolean;
  }>(),
  {
    name: '',
    count: undefined,
    active: false,
    interactive: false,
    size: 'sm',
    showIcon: true,
    icon: '',
    showArrow: false,
    isUngrouped: false,
  }
);

const emit = defineEmits<{
  (e: 'click', event: MouseEvent): void;
}>();

const displayName = computed(() => {
  if (props.isUngrouped) return props.name || '未分组';
  return props.name || '未分组';
});

const badgeStyle = computed(() => {
  return getGroupBadgeStyle(props.isUngrouped ? '' : props.name, props.active);
});

function handleClick(e: MouseEvent) {
  if (props.interactive) {
    emit('click', e);
  }
}
</script>

<style scoped>
.group-badge {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  border-width: 1px;
  border-style: solid;
  border-radius: 6px;
  font-weight: 500;
  white-space: nowrap;
  box-sizing: border-box;
  user-select: none;
  line-height: 1.2;
}

/* 交互态 (作为可点击组件 / 筛选按钮) */
button.group-badge,
.group-badge.is-interactive {
  cursor: pointer;
  background: none;
  font-family: inherit;
  transition: all 0.16s cubic-bezier(0.4, 0, 0.2, 1);
}

.group-badge.is-interactive:hover {
  transform: translateY(-1px);
  filter: brightness(1.15);
}

.group-badge.is-active {
  font-weight: 600;
}

/* 尺寸变体 */
.size-sm {
  font-size: 0.74rem;
  padding: 2px 7px;
  height: 24px;
}
.size-sm .badge-name {
  max-width: 95px;
}

.size-md {
  font-size: 0.8rem;
  padding: 4px 10px;
  height: 28px;
}
.size-md .badge-name {
  max-width: 140px;
}

.badge-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.badge-icon {
  font-size: 0.85em;
  line-height: 1;
}

.badge-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  height: 16px;
  padding: 0 4px;
  background: rgba(255, 255, 255, 0.15);
  border-radius: 8px;
  font-size: 0.7rem;
  font-weight: 600;
  margin-left: 2px;
}

.badge-arrow {
  font-size: 0.68rem;
  opacity: 0.75;
  margin-left: 1px;
  transition: transform 0.15s ease;
}

.is-active .badge-arrow {
  transform: rotate(180deg);
}
</style>

