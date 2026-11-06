<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content">
      <div class="modal-header">
        <h2>📦 账号数据导出与导入</h2>
        <button class="close-btn" @click="$emit('close')">×</button>
      </div>

      <div class="tabs">
        <button
          :class="['tab', activeTab === 'export' ? 'active' : '']"
          @click="activeTab = 'export'"
        >
          数据导出
        </button>
        <button
          :class="['tab', activeTab === 'import' ? 'active' : '']"
          @click="activeTab = 'import'"
        >
          批量导入
        </button>
      </div>

      <!-- 导出选项卡 -->
      <div v-if="activeTab === 'export'" class="tab-body">
        <div class="format-selector">
          <label class="radio-pill" :class="{ active: exportFormat === 'text' }">
            <input type="radio" v-model="exportFormat" value="text" @change="refreshExport" />
            <span>📜 快捷文本 (---- 分隔)</span>
          </label>
          <label class="radio-pill" :class="{ active: exportFormat === 'json' }">
            <input type="radio" v-model="exportFormat" value="json" @change="refreshExport" />
            <span>🗄️ 完整 JSON 数据</span>
          </label>
        </div>

        <div v-if="exportFormat === 'text'" class="filter-row">
          <span class="filter-label">导出平台范围:</span>
          <select v-model="exportPlatform" @change="refreshExport" class="platform-select">
            <option value="">全部账号</option>
            <option value="Google">仅 Google</option>
            <option value="ChatGPT">仅 ChatGPT</option>
          </select>
        </div>

        <div class="warning-banner">
          ⚠️ 警告：导出的数据包含账号、明文密码与 2FA 密钥，请务必存放在安全离线媒介中，严防泄露！
        </div>

        <div class="form-group">
          <textarea :value="exportData" rows="9" readonly class="mono export-textarea"></textarea>
        </div>

        <div class="action-bar">
          <button class="btn-primary" @click="copyExport">复制到剪贴板</button>
          <button class="btn-secondary" @click="downloadFile">
            保存为 {{ exportFormat === 'json' ? '.json' : '.txt' }} 文件
          </button>
        </div>
      </div>

      <!-- 导入选项卡 -->
      <div v-else class="tab-body">
        <div class="info-banner">
          💡 智能容错支持：直接粘贴 JSON 数组，或多行文本（支持 ---- 分隔、制表符、空格、换行拼接与 ChatGPT 账密格式）。
        </div>

        <div class="form-group">
          <div class="import-header">
            <label>粘贴导入数据</label>
            <span v-if="parsedCount > 0" class="parsed-hint">
              ✨ 成功识别出 {{ parsedCount }} 个账号
            </span>
          </div>
          <textarea
            v-model="importContent"
            @input="handleImportInput"
            rows="8"
            placeholder="例如:
user1@gmail.com----pwd123----recovery1@outlook.com----JBSWY3DPEHPK3PXP
user2@gmail.com----pwd456----recovery2@outlook.com----HXDMVJECJJWSRB3H
或直接粘贴由本系统导出的完整 JSON"
            class="mono import-textarea"
          ></textarea>
        </div>

        <!-- 导入至目标分组 -->
        <div class="import-group-row">
          <label class="group-label">统一导入至分组 (可选):</label>
          <input
            v-model="importGroup"
            type="text"
            placeholder="留空则按各账号原样导入，或输入分组名称..."
            class="input-import-group"
            list="import-groups-list"
          />
          <datalist id="import-groups-list">
            <option v-for="g in existingGroups" :key="g" :value="g" />
          </datalist>
        </div>

        <div v-if="importError" class="error-msg">
          {{ importError }}
        </div>

        <div class="action-bar">
          <button
            class="btn-primary"
            :disabled="importing || parsedCount === 0"
            @click="handleImport"
          >
            {{ importing ? '导入中...' : `确认导入全部 (${parsedCount})` }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { api } from '../api';
import { parseAccountText } from '../utils/parser';
import type { GoogleAccount } from '../types';
import {
  normalizeGroupName,
  extractGroupPrefix,
  generateGroupAlias,
  getNextGroupIndex,
} from '../utils/group-helper';

const props = defineProps<{
  existingGroups?: string[];
  accounts?: GoogleAccount[];
}>();

const emit = defineEmits(['close', 'toast', 'refresh']);

const activeTab = ref<'export' | 'import'>('export');
const exportFormat = ref<'text' | 'json'>('text');
const exportPlatform = ref<string>('');
const exportData = ref('');

const importContent = ref('');
const importGroup = ref('');
const importing = ref(false);
const importError = ref('');
const parsedCount = ref(0);
let parsedList: Partial<GoogleAccount>[] = [];

async function refreshExport() {
  try {
    if (exportFormat.value === 'json') {
      exportData.value = await api.exportAccountsJson();
    } else {
      exportData.value = await api.exportAccountsText(exportPlatform.value);
    }
  } catch (err: unknown) {
    exportData.value = `导出失败: ${err instanceof Error ? err.message : String(err)}`;
  }
}

onMounted(() => {
  refreshExport();
});

async function copyExport() {
  try {
    await navigator.clipboard.writeText(exportData.value);
    emit('toast', '已复制导出数据到剪贴板');
  } catch {
    emit('toast', '复制失败，请手动全选复制');
  }
}

function downloadFile() {
  const isJson = exportFormat.value === 'json';
  const blob = new Blob([exportData.value], {
    type: isJson ? 'application/json' : 'text/plain;charset=utf-8',
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  const dateStr = new Date().toISOString().slice(0, 10);
  a.download = `accounts_export_${dateStr}.${isJson ? 'json' : 'txt'}`;
  a.click();
  URL.revokeObjectURL(url);
  emit('toast', '已开始下载导出文件');
}

function handleImportInput() {
  importError.value = '';
  const text = importContent.value.trim();
  if (!text) {
    parsedCount.value = 0;
    parsedList = [];
    return;
  }

  // Check if valid JSON array
  if (text.startsWith('[') && text.endsWith(']')) {
    try {
      const arr = JSON.parse(text);
      if (Array.isArray(arr)) {
        parsedList = arr;
        parsedCount.value = arr.length;
        return;
      }
    } catch {
      // fallback to parser
    }
  }

  // Fallback to Courier-style parser
  const list = parseAccountText(text);
  parsedList = list;
  parsedCount.value = list.length;
}

async function handleImport() {
  if (parsedList.length === 0) return;
  importing.value = true;
  importError.value = '';

  const rawGroup = importGroup.value.trim();
  const fallbackGroup = normalizeGroupName(rawGroup);
  const prefix = extractGroupPrefix(fallbackGroup);
  let nextIdx = fallbackGroup ? getNextGroupIndex(props.accounts || [], fallbackGroup) : 1;

  const listToImport = parsedList.map((item) => {
    const itemGroup = normalizeGroupName(item.group) || fallbackGroup;
    let alias = (item.account_name || '').trim();
    if (!alias && itemGroup) {
      if (itemGroup === fallbackGroup) {
        alias = generateGroupAlias(prefix, nextIdx++);
      } else {
        const itemPrefix = extractGroupPrefix(itemGroup);
        alias = generateGroupAlias(
          itemPrefix,
          getNextGroupIndex(props.accounts || [], itemGroup)
        );
      }
    }
    return {
      ...item,
      group: itemGroup,
      account_name: alias || (item.account_email ? item.account_email.split('@')[0] : ''),
    };
  });

  try {
    const imported = await api.batchImportAccounts(listToImport);
    emit('toast', `成功批量导入 ${imported} 个账号！`);
    emit('refresh');
    emit('close');
  } catch (err: unknown) {
    importError.value = `导入失败: ${err instanceof Error ? err.message : String(err)}`;
  } finally {
    importing.value = false;
  }
}
</script>

<style scoped>
.import-group-row {
  display: flex;
  align-items: center;
  gap: 10px;
  background: rgba(15, 23, 42, 0.4);
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  padding: 8px 12px;
}

.group-label {
  font-size: 0.8rem;
  color: #94a3b8;
  font-weight: 500;
  white-space: nowrap;
}

.input-import-group {
  flex: 1;
  background: #0f172a;
  border: 1px solid #334155;
  color: #f1f5f9;
  border-radius: 6px;
  padding: 6px 10px;
  font-size: 0.82rem;
}
.input-import-group:focus {
  outline: none;
  border-color: #38bdf8;
}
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

.modal-content {
  background: var(--bg-card, #1e293b);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 12px;
  width: 100%;
  max-width: 600px;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.6);
  display: flex;
  flex-direction: column;
}

.modal-header {
  padding: 14px 20px;
  border-bottom: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.modal-header h2 {
  font-size: 1.15rem;
  font-weight: 700;
  color: #f8fafc;
  margin: 0;
}
.close-btn {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 1.4rem;
  cursor: pointer;
}

.tabs {
  display: flex;
  background: rgba(15, 23, 42, 0.5);
  border-bottom: 1px solid var(--border-color, #334155);
}
.tab {
  flex: 1;
  padding: 12px;
  background: none;
  border: none;
  border-bottom: 2px solid transparent;
  color: #94a3b8;
  font-weight: 600;
  font-size: 0.88rem;
  cursor: pointer;
  transition: all 0.2s;
}
.tab.active {
  color: #38bdf8;
  border-bottom-color: #38bdf8;
  background: rgba(56, 189, 248, 0.05);
}

.tab-body {
  padding: 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.format-selector {
  display: flex;
  gap: 10px;
}
.radio-pill {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 8px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  cursor: pointer;
  font-size: 0.82rem;
  font-weight: 600;
  color: #cbd5e1;
}
.radio-pill input { display: none; }
.radio-pill.active {
  background: rgba(56, 189, 248, 0.15);
  border-color: #38bdf8;
  color: #38bdf8;
}

.filter-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 0.82rem;
  color: #cbd5e1;
}
.platform-select {
  background: #0f172a;
  border: 1px solid var(--border-color, #334155);
  color: #f8fafc;
  border-radius: 6px;
  padding: 4px 8px;
  font-size: 0.8rem;
}

.warning-banner {
  background: rgba(244, 63, 94, 0.12);
  border: 1px solid rgba(244, 63, 94, 0.28);
  color: #fecdd3;
  padding: 8px 12px;
  border-radius: 6px;
  font-size: 0.78rem;
}

.info-banner {
  background: rgba(56, 189, 248, 0.1);
  border: 1px solid rgba(56, 189, 248, 0.25);
  color: #bae6fd;
  padding: 8px 12px;
  border-radius: 6px;
  font-size: 0.78rem;
}

.import-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 4px;
}
.parsed-hint {
  font-size: 0.78rem;
  color: #34d399;
  font-weight: 600;
}

.export-textarea, .import-textarea {
  width: 100%;
  background: #0f172a;
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  padding: 10px;
  color: #f8fafc;
  font-size: 0.82rem;
  box-sizing: border-box;
  resize: vertical;
}

.error-msg {
  color: #f43f5e;
  font-size: 0.8rem;
}

.action-bar {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 4px;
}

.btn-primary {
  background: #0284c7;
  color: #fff;
  border: none;
  border-radius: 6px;
  padding: 8px 16px;
  font-size: 0.85rem;
  font-weight: 600;
  cursor: pointer;
}
.btn-primary:hover:not(:disabled) { background: #0369a1; }
.btn-primary:disabled { opacity: 0.5; cursor: not-allowed; }

.btn-secondary {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  border-radius: 6px;
  padding: 8px 16px;
  font-size: 0.85rem;
  cursor: pointer;
}
.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }
</style>
