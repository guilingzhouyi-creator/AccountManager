<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content batch-rename-modal">
      <div class="modal-header">
        <div class="header-title-row">
          <span class="header-icon">✏️</span>
          <div>
            <h3>批量重命名与归组规范化</h3>
            <p class="subtitle">
              依据「XXX分组」与「XX1, XX2, XX3...」前缀递增规范，为选中的
              <strong>{{ selectedAccounts.length }}</strong> 个账号重命名
            </p>
          </div>
        </div>
        <button type="button" class="close-btn" @click="$emit('close')">&times;</button>
      </div>

      <div class="modal-body">
        <!-- 目标分组与前缀配置区 -->
        <div class="config-grid">
          <div class="form-group">
            <label class="form-label">
              <span>目标分组</span>
              <span class="label-hint">（格式将自动统一为「XXX分组」）</span>
            </label>
            <div class="input-with-datalist">
              <input
                type="text"
                v-model="rawGroupName"
                class="form-input"
                placeholder="例如: Google / 运营"
                list="batch-rename-groups-datalist"
                @input="handleGroupInput"
              />
              <datalist id="batch-rename-groups-datalist">
                <option v-for="g in existingGroups" :key="g" :value="g">
                  {{ g }}
                </option>
              </datalist>
            </div>
            <div class="group-preview-tag" v-if="normalizedGroup">
              规范化分组名: <strong>{{ normalizedGroup }}</strong>
            </div>
          </div>

          <div class="form-group">
            <label class="form-label">
              <span>别名前缀</span>
              <span class="label-hint">（自动基于分组去除末尾「分组」）</span>
            </label>
            <input
              type="text"
              v-model="customPrefix"
              class="form-input"
              placeholder="例如: Google / 运营"
            />
          </div>
        </div>

        <!-- 编号递增策略 -->
        <div class="strategy-section">
          <label class="form-label">编号递增策略</label>
          <div class="radio-options-row">
            <label class="radio-card" :class="{ active: strategy === 'continue' }">
              <input
                type="radio"
                v-model="strategy"
                value="continue"
                name="rename-strategy"
              />
              <div class="radio-info">
                <span class="radio-title">接续分组现有最大序号（推荐）</span>
                <span class="radio-desc">
                  自动检测组内既有账号序号，从
                  <strong>{{ nextStartIndex }}</strong> 起连续递增
                </span>
              </div>
            </label>

            <label class="radio-card" :class="{ active: strategy === 'from_one' }">
              <input
                type="radio"
                v-model="strategy"
                value="from_one"
                name="rename-strategy"
              />
              <div class="radio-info">
                <span class="radio-title">从 1 重新编号</span>
                <span class="radio-desc">
                  所选账号统一由 <strong>1</strong> 起递增（如 {{ currentPrefix }}1, {{ currentPrefix }}2...）
                </span>
              </div>
            </label>
          </div>
        </div>

        <!-- 归组选项 -->
        <div class="checkbox-row">
          <label class="checkbox-label">
            <input type="checkbox" v-model="assignGroup" />
            <span>同时将选中的 {{ selectedAccounts.length }} 个账号归入「{{ normalizedGroup || '未分组' }}」</span>
          </label>
        </div>

        <!-- 实时变更新旧对照预览 -->
        <div class="preview-section">
          <div class="preview-header">
            <span class="preview-title">实时改名与归组效果预览 ({{ previewItems.length }})</span>
            <span class="preview-badge">规范化: {{ currentPrefix }}1, {{ currentPrefix }}2...</span>
          </div>

          <div class="preview-table-wrapper">
            <table class="preview-table">
              <thead>
                <tr>
                  <th style="width: 50px">#</th>
                  <th>账号 / 邮箱</th>
                  <th>当前别名</th>
                  <th>重命名后别名</th>
                  <th v-if="assignGroup">目标分组</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(item, index) in previewItems" :key="item.id">
                  <td class="mono idx-col">{{ index + 1 }}</td>
                  <td class="mono email-col">{{ item.account_email }}</td>
                  <td class="old-val">{{ item.account_name || '（无）' }}</td>
                  <td class="new-val">
                    <span class="alias-pill">{{ item.newName }}</span>
                  </td>
                  <td v-if="assignGroup" class="group-col">
                    <span class="group-pill">{{ item.newGroup || '未分组' }}</span>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </div>

      <div class="modal-footer">
        <button type="button" class="btn-cancel" @click="$emit('close')">取消</button>
        <button
          type="button"
          class="btn-confirm"
          :disabled="busy || selectedAccounts.length === 0"
          @click="handleConfirm"
        >
          <span v-if="busy">正在批量更新...</span>
          <span v-else>确认批量重命名 ({{ selectedAccounts.length }})</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue';
import type { GoogleAccount } from '../types';
import {
  normalizeGroupName,
  extractGroupPrefix,
  generateGroupAlias,
  getNextGroupIndex,
} from '../utils/group-helper';

const props = withDefaults(
  defineProps<{
    accounts: GoogleAccount[];
    selectedIds: string[];
    existingGroups: string[];
    initialGroup?: string;
    busy?: boolean;
  }>(),
  {
    busy: false,
  }
);

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'apply', payload: Array<{ id: string; newName: string; newGroup?: string }>): void;
}>();

const rawGroupName = ref('');
const customPrefix = ref('');
const strategy = ref<'continue' | 'from_one'>('continue');
const assignGroup = ref(true);

const selectedAccounts = computed(() => {
  const set = new Set(props.selectedIds);
  return props.accounts.filter((a) => set.has(a.id));
});

onMounted(() => {
  if (props.initialGroup && props.initialGroup !== '__UNGROUPED__') {
    rawGroupName.value = props.initialGroup;
  } else if (selectedAccounts.value.length > 0) {
    const firstGroup = selectedAccounts.value.find((a) => a.group)?.group;
    if (firstGroup) rawGroupName.value = firstGroup;
  }
  syncPrefixFromGroup();
});

function handleGroupInput() {
  syncPrefixFromGroup();
}

function syncPrefixFromGroup() {
  const norm = normalizeGroupName(rawGroupName.value);
  customPrefix.value = extractGroupPrefix(norm);
}

const normalizedGroup = computed(() => {
  return normalizeGroupName(rawGroupName.value);
});

const currentPrefix = computed(() => {
  if (customPrefix.value.trim()) return customPrefix.value.trim();
  return extractGroupPrefix(normalizedGroup.value);
});

// 计算接续现有分组的最大起始序号
const nextStartIndex = computed(() => {
  const normTarget = normalizedGroup.value;
  if (!normTarget) return 1;
  const selectedSet = new Set(props.selectedIds);
  const remaining = props.accounts.filter((a) => !selectedSet.has(a.id));
  return getNextGroupIndex(remaining, normTarget);
});

// 实时预览项列表
const previewItems = computed(() => {
  const prefix = currentPrefix.value;
  const startIdx = strategy.value === 'from_one' ? 1 : nextStartIndex.value;
  const targetGroup = normalizedGroup.value;

  return selectedAccounts.value.map((acc, index) => {
    const newName = generateGroupAlias(prefix, startIdx + index);
    return {
      id: acc.id,
      account_email: acc.account_email,
      account_name: acc.account_name,
      newName,
      newGroup: assignGroup.value ? targetGroup : (acc.group || ''),
    };
  });
});

function handleConfirm() {
  if (props.busy || selectedAccounts.value.length === 0) return;
  const payload = previewItems.value.map((item) => ({
    id: item.id,
    newName: item.newName,
    newGroup: assignGroup.value ? item.newGroup : undefined,
  }));
  emit('apply', payload);
}
</script>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.75);
  backdrop-filter: blur(4px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
  padding: 16px;
}

.modal-content.batch-rename-modal {
  background: #0f172a;
  border: 1px solid #334155;
  border-radius: 12px;
  width: 100%;
  max-width: 680px;
  max-height: 90vh;
  display: flex;
  flex-direction: column;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.5);
  overflow: hidden;
}

.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  border-bottom: 1px solid #1e293b;
  background: #111e38;
}

.header-title-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.header-icon {
  font-size: 24px;
}

.modal-header h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  color: #f1f5f9;
}

.subtitle {
  margin: 2px 0 0;
  font-size: 12px;
  color: #94a3b8;
}

.close-btn {
  background: transparent;
  border: none;
  font-size: 22px;
  color: #64748b;
  cursor: pointer;
  line-height: 1;
}
.close-btn:hover {
  color: #f1f5f9;
}

.modal-body {
  padding: 20px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.config-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}

.form-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.form-label {
  font-size: 12px;
  font-weight: 600;
  color: #cbd5e1;
  display: flex;
  align-items: center;
  gap: 4px;
}

.label-hint {
  font-size: 11px;
  font-weight: normal;
  color: #64748b;
}

.form-input {
  background: #1e293b;
  border: 1px solid #334155;
  border-radius: 6px;
  color: #f1f5f9;
  padding: 8px 12px;
  font-size: 13px;
  outline: none;
  transition: border-color 0.15s;
}
.form-input:focus {
  border-color: #38bdf8;
}

.group-preview-tag {
  font-size: 11px;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
  padding: 3px 8px;
  border-radius: 4px;
  margin-top: 2px;
}

.strategy-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.radio-options-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}

.radio-card {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid #334155;
  border-radius: 8px;
  background: #162033;
  cursor: pointer;
  transition: all 0.15s;
}
.radio-card:hover {
  border-color: #475569;
}
.radio-card.active {
  border-color: #38bdf8;
  background: rgba(56, 189, 248, 0.08);
}
.radio-card input {
  margin-top: 3px;
  cursor: pointer;
}

.radio-info {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.radio-title {
  font-size: 12px;
  font-weight: 600;
  color: #f1f5f9;
}
.radio-desc {
  font-size: 11px;
  color: #94a3b8;
  line-height: 1.3;
}

.checkbox-row {
  display: flex;
  align-items: center;
}
.checkbox-label {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: #cbd5e1;
  cursor: pointer;
}

.preview-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.preview-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.preview-title {
  font-size: 12px;
  font-weight: 600;
  color: #cbd5e1;
}
.preview-badge {
  font-size: 11px;
  color: #34d399;
  background: rgba(52, 211, 153, 0.1);
  padding: 2px 6px;
  border-radius: 4px;
}

.preview-table-wrapper {
  max-height: 220px;
  overflow-y: auto;
  border: 1px solid #334155;
  border-radius: 6px;
  background: #111a2e;
}

.preview-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
}
.preview-table th {
  background: #16223a;
  color: #94a3b8;
  padding: 8px 10px;
  text-align: left;
  font-weight: 600;
  border-bottom: 1px solid #334155;
}
.preview-table td {
  padding: 7px 10px;
  border-bottom: 1px solid #1e293b;
  color: #cbd5e1;
}
.idx-col {
  color: #64748b;
}
.email-col {
  color: #94a3b8;
  max-width: 180px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.old-val {
  color: #64748b;
  text-decoration: line-through;
}
.new-val .alias-pill {
  background: rgba(56, 189, 248, 0.15);
  color: #38bdf8;
  border: 1px solid rgba(56, 189, 248, 0.3);
  padding: 1px 6px;
  border-radius: 4px;
  font-weight: 600;
}
.group-col .group-pill {
  background: rgba(52, 211, 153, 0.15);
  color: #34d399;
  border: 1px solid rgba(52, 211, 153, 0.3);
  padding: 1px 6px;
  border-radius: 4px;
}

.modal-footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 10px;
  padding: 14px 20px;
  border-top: 1px solid #1e293b;
  background: #0d1526;
}

.btn-cancel {
  background: transparent;
  border: 1px solid #475569;
  color: #94a3b8;
  padding: 7px 16px;
  border-radius: 6px;
  font-size: 13px;
  cursor: pointer;
  transition: all 0.15s;
}
.btn-cancel:hover {
  background: rgba(255, 255, 255, 0.05);
  color: #f1f5f9;
}

.btn-confirm {
  background: #0284c7;
  border: none;
  color: #ffffff;
  padding: 7px 18px;
  border-radius: 6px;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.15s;
}
.btn-confirm:hover:not(:disabled) {
  background: #0369a1;
}
.btn-confirm:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
</style>
