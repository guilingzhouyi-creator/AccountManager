<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content">
      <div class="modal-header">
        <h2>离线数据导出与导入</h2>
        <button class="close-btn" @click="$emit('close')">×</button>
      </div>

      <div class="tabs">
        <button
          :class="['tab', activeTab === 'export' ? 'active' : '']"
          @click="activeTab = 'export'"
        >
          导出明文备份
        </button>
        <button
          :class="['tab', activeTab === 'import' ? 'active' : '']"
          @click="activeTab = 'import'"
        >
          批量导入账号
        </button>
      </div>

      <!-- 导出选项卡 -->
      <div v-if="activeTab === 'export'" class="tab-body">
        <div class="warning-banner">
          ⚠️ 警告：导出的 JSON 包含账号、明文密码与 2FA 密钥，请务必存放在安全离线媒介中，严防泄露！
        </div>

        <div class="form-group">
          <label>导出的 JSON 数据</label>
          <textarea :value="exportJson" rows="10" readonly class="mono"></textarea>
        </div>

        <div class="action-bar">
          <button class="btn-primary" @click="copyExport">复制到剪贴板</button>
          <button class="btn-secondary" @click="downloadJsonFile">保存为 JSON 文件</button>
        </div>
      </div>

      <!-- 导入选项卡 -->
      <div v-else class="tab-body">
        <div class="info-banner">
          💡 提示：粘贴符合格式的 JSON 数组（可由本软件导出的 JSON 结构），批量合并到当前保险箱中。
        </div>

        <div class="form-group">
          <label>粘贴导入的 JSON 数据</label>
          <textarea
            v-model="importContent"
            rows="10"
            placeholder="[ { &quot;account_email&quot;: &quot;...&quot;, &quot;account_name&quot;: &quot;...&quot;, &quot;password&quot;: &quot;...&quot;, &quot;two_factor_secret&quot;: &quot;...&quot; } ]"
            class="mono"
          ></textarea>
        </div>

        <div v-if="importError" class="error-msg">
          {{ importError }}
        </div>

        <div class="action-bar">
          <button class="btn-primary" :disabled="importing" @click="handleImport">
            {{ importing ? '导入中...' : '开始导入合并' }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { api } from '../api';

const emit = defineEmits(['close', 'toast', 'refresh']);

const activeTab = ref('export');
const exportJson = ref('');
const importContent = ref('');
const importing = ref(false);
const importError = ref('');

onMounted(async () => {
  try {
    exportJson.value = await api.exportAccountsJson();
  } catch (err) {
    exportJson.value = `导出失败: ${err}`;
  }
});

const copyExport = async () => {
  try {
    await navigator.clipboard.writeText(exportJson.value);
    emit('toast', '已复制导出数据到剪贴板');
  } catch {
    emit('toast', '复制失败，请手动全选复制');
  }
};

const downloadJsonFile = () => {
  const blob = new Blob([exportJson.value], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `google_accounts_backup_${new Date().toISOString().slice(0, 10)}.json`;
  a.click();
  URL.revokeObjectURL(url);
  emit('toast', '已触发文件下载');
};

const handleImport = async () => {
  importError.value = '';
  if (!importContent.value.trim()) {
    importError.value = '请先粘贴要导入的 JSON 内容';
    return;
  }

  importing.value = true;
  try {
    const count = await api.importAccountsJson(importContent.value.trim());
    emit('toast', `成功导入 ${count} 个账号！`);
    emit('refresh');
    emit('close');
  } catch (err) {
    importError.value = `导入解析失败: ${err}`;
  } finally {
    importing.value = false;
  }
};
</script>

<style scoped>
.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 16px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border-color);
}

.close-btn {
  background: transparent;
  color: var(--text-muted);
  font-size: 24px;
}

.tabs {
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
  border-bottom: 1px solid var(--border-color);
}

.tab {
  background: transparent;
  color: var(--text-muted);
  padding: 8px 16px;
  border-bottom: 2px solid transparent;
  font-size: 14px;
  font-weight: 500;
}

.tab.active {
  color: var(--accent);
  border-bottom-color: var(--accent);
}

.warning-banner {
  background-color: rgba(245, 158, 11, 0.15);
  border: 1px solid rgba(245, 158, 11, 0.3);
  color: var(--warning);
  padding: 10px 14px;
  border-radius: 8px;
  font-size: 13px;
  margin-bottom: 16px;
}

.info-banner {
  background-color: rgba(56, 189, 248, 0.1);
  border: 1px solid rgba(56, 189, 248, 0.2);
  color: var(--accent);
  padding: 10px 14px;
  border-radius: 8px;
  font-size: 13px;
  margin-bottom: 16px;
}

.form-group {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-bottom: 16px;
}

.form-group label {
  font-size: 13px;
  color: var(--text-muted);
}

textarea {
  width: 100%;
  resize: vertical;
  font-size: 12px;
  line-height: 1.4;
}

.action-bar {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
}

.error-msg {
  color: var(--danger);
  font-size: 13px;
  margin-bottom: 12px;
}
</style>
