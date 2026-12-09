<template>
  <div class="vault-switcher-block">
    <div class="section-label-row">
      <label class="section-title">
        🗄️ 切换登录密码箱
        <span class="vault-count-badge" v-if="vaults.length > 0">
          ({{ vaults.length }} 个可用)
        </span>
      </label>
      <button
        type="button"
        class="btn-rescan-vaults"
        @click="$emit('rescan')"
        :disabled="scanning"
        title="重新扫描用户数据目录中的所有密码箱"
      >
        <span :class="{ 'spin-icon': scanning }">🔄</span>
        <span>{{ scanning ? '扫描中...' : '重新扫描' }}</span>
      </button>
    </div>

    <!-- 已发现的密码箱卡片切换列表 -->
    <div v-if="vaults.length > 0" class="discovered-vault-list">
      <div
        v-for="v in vaults"
        :key="v.absolute_path"
        class="discovered-vault-item"
        :class="{ active: isCurrent(v.absolute_path) }"
        @click="$emit('select', v.absolute_path)"
        :title="'点击切换至此密码箱: ' + v.absolute_path"
      >
        <div class="vault-item-left">
          <span class="vault-item-icon">{{ isCurrent(v.absolute_path) ? '🔓' : '🔒' }}</span>
          <div class="vault-item-details">
            <div class="vault-item-name-row">
              <span class="vault-item-name">{{ v.file_name }}</span>
              <span v-if="isCurrent(v.absolute_path)" class="vault-item-badge">当前已选</span>
            </div>
            <div class="vault-item-meta">
              <span class="vault-item-size">{{ v.formatted_size }}</span>
              <span class="vault-item-sep" v-if="v.modified_at">·</span>
              <span class="vault-item-time" v-if="v.modified_at">{{ v.modified_at }}</span>
            </div>
          </div>
        </div>
        <div class="vault-item-right">
          <span v-if="isCurrent(v.absolute_path)" class="vault-item-check">✓</span>
          <span v-else class="vault-item-switch-btn">切换 ➜</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { VaultFileMetadata } from '../types';
import { arePathsEqual } from '../utils/path';

const props = defineProps<{
  vaults: VaultFileMetadata[];
  currentPath: string;
  scanning: boolean;
}>();

defineEmits<{
  (e: 'select', absolutePath: string): void;
  (e: 'rescan'): void;
}>();

function isCurrent(path: string): boolean {
  if (!props.currentPath) return false;
  return arePathsEqual(path, props.currentPath);
}
</script>

<style scoped>
.vault-switcher-block {
  background: rgba(15, 23, 42, 0.5);
  border: 1px solid rgba(51, 65, 85, 0.6);
  border-radius: 10px;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.section-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.section-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary, #cbd5e1);
}

.btn-rescan-vaults {
  background: transparent;
  border: none;
  color: #38bdf8;
  font-size: 11px;
  display: flex;
  align-items: center;
  gap: 4px;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 4px;
  transition: all 0.15s ease;
}
.btn-rescan-vaults:hover:not(:disabled) {
  background: rgba(56, 189, 248, 0.12);
}
.btn-rescan-vaults:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.spin-icon {
  display: inline-block;
  animation: spin 1s linear infinite;
}

.vault-count-badge {
  font-size: 11px;
  color: #94a3b8;
  font-weight: normal;
  margin-left: 4px;
}

.discovered-vault-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 165px;
  overflow-y: auto;
  padding-right: 4px;
}

.discovered-vault-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  background: rgba(30, 41, 59, 0.45);
  border: 1px solid rgba(51, 65, 85, 0.5);
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.discovered-vault-item:hover {
  background: rgba(56, 189, 248, 0.08);
  border-color: rgba(56, 189, 248, 0.4);
}

.discovered-vault-item.active {
  background: rgba(56, 189, 248, 0.14);
  border-color: #38bdf8;
  box-shadow: 0 0 10px rgba(56, 189, 248, 0.15);
}

.vault-item-left {
  display: flex;
  align-items: center;
  gap: 10px;
  overflow: hidden;
}

.vault-item-icon {
  font-size: 16px;
  flex-shrink: 0;
}

.vault-item-details {
  display: flex;
  flex-direction: column;
  gap: 2px;
  overflow: hidden;
}

.vault-item-name-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.vault-item-name {
  font-size: 13px;
  font-weight: 600;
  color: #f1f5f9;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.vault-item-badge {
  font-size: 10px;
  background: #38bdf8;
  color: #0f172a;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 4px;
  white-space: nowrap;
}

.vault-item-meta {
  font-size: 11px;
  color: #94a3b8;
  display: flex;
  align-items: center;
  gap: 4px;
}

.vault-item-size {
  color: #cbd5e1;
}

.vault-item-sep {
  color: #475569;
}

.vault-item-right {
  flex-shrink: 0;
  margin-left: 8px;
}

.vault-item-check {
  font-size: 14px;
  font-weight: bold;
  color: #34d399;
}

.vault-item-switch-btn {
  font-size: 11px;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
  padding: 2px 8px;
  border-radius: 4px;
  font-weight: 500;
  transition: all 0.15s ease;
}

.discovered-vault-item:hover .vault-item-switch-btn {
  background: #38bdf8;
  color: #0f172a;
}
</style>
