<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick } from 'vue';
import { api } from '../api';

const emit = defineEmits<{
  (e: 'close'): void;
}>();

const logs = ref<string[]>([]);
const loading = ref(false);
const autoRefresh = ref(false);
const searchQuery = ref('');
const levelFilter = ref<'ALL' | 'ERROR' | 'WARN' | 'INFO' | 'DEBUG'>('ALL');
const autoScroll = ref(true);
const logContainer = ref<HTMLDivElement | null>(null);
const logStats = ref<{ path: string; size_mb: string; exists: boolean } | null>(null);
const copiedNotice = ref(false);
let refreshTimer: number | null = null;

const fetchLogs = async () => {
  loading.value = true;
  try {
    const [fetchedLogs, stats] = await Promise.all([
      api.getRecentLogs(300),
      api.getLogStats().catch(() => null),
    ]);
    logs.value = fetchedLogs || [];
    if (stats) {
      logStats.value = stats;
    }
    if (autoScroll.value) {
      await nextTick();
      if (logContainer.value) {
        logContainer.value.scrollTop = logContainer.value.scrollHeight;
      }
    }
  } catch (err) {
    console.error('获取日志失败:', err);
  } finally {
    loading.value = false;
  }
};

const handleOpenDir = async () => {
  try {
    await api.openLogsDir();
  } catch (err) {
    alert('打开日志目录失败: ' + err);
  }
};

const handleClearLogs = async () => {
  if (!confirm('确定清空当前日志文件？历史备份与崩溃记录也将被清理。')) {
    return;
  }
  try {
    await api.clearLogs();
    await fetchLogs();
  } catch (err) {
    alert('清空日志失败: ' + err);
  }
};

const handleCopyAll = async () => {
  try {
    const text = filteredLogs.value.join('\n');
    await navigator.clipboard.writeText(text);
    copiedNotice.value = true;
    setTimeout(() => {
      copiedNotice.value = false;
    }, 2000);
  } catch (err) {
    alert('复制失败: ' + err);
  }
};

const toggleAutoRefresh = () => {
  autoRefresh.value = !autoRefresh.value;
  if (autoRefresh.value) {
    refreshTimer = window.setInterval(fetchLogs, 2000);
  } else if (refreshTimer) {
    clearInterval(refreshTimer);
    refreshTimer = null;
  }
};

const filteredLogs = computed(() => {
  let list = logs.value;
  if (levelFilter.value !== 'ALL') {
    const targetTag = `[${levelFilter.value.padEnd(5, ' ')}]`;
    list = list.filter((l) => l.includes(targetTag) || l.includes(`[${levelFilter.value}]`));
  }
  if (searchQuery.value.trim()) {
    const q = searchQuery.value.toLowerCase().trim();
    list = list.filter((l) => l.toLowerCase().includes(q));
  }
  return list;
});

const getLineClass = (line: string): string => {
  if (line.includes('[ERROR]') || line.includes('💥 [FATAL PANIC]')) return 'line-error';
  if (line.includes('[WARN ]')) return 'line-warn';
  if (line.includes('[INFO ]')) return 'line-info';
  if (line.includes('[DEBUG]')) return 'line-debug';
  return '';
};

onMounted(() => {
  fetchLogs();
});

onUnmounted(() => {
  if (refreshTimer) {
    clearInterval(refreshTimer);
  }
});
</script>

<template>
  <div class="log-modal-overlay" @click.self="emit('close')">
    <div class="log-modal-content">
      <!-- 头部 -->
      <div class="modal-header">
        <div class="header-title">
          <span class="header-icon">📋</span>
          <div>
            <h3>系统运行与排障日志 (app.log)</h3>
            <span class="header-meta" v-if="logStats">
              文件大小: <strong>{{ logStats.size_mb }}</strong> | 路径: <code>{{ logStats.path }}</code>
            </span>
          </div>
        </div>
        <button class="close-btn" @click="emit('close')" title="关闭">✕</button>
      </div>

      <!-- 工具栏 -->
      <div class="toolbar">
        <div class="toolbar-left">
          <div class="filter-group">
            <span class="filter-label">级别:</span>
            <select v-model="levelFilter" class="select-input">
              <option value="ALL">全部 (All)</option>
              <option value="ERROR">🔴 错误 (ERROR)</option>
              <option value="WARN">🟠 警告 (WARN)</option>
              <option value="INFO">🔵 信息 (INFO)</option>
              <option value="DEBUG">🟣 调试 (DEBUG)</option>
            </select>
          </div>

          <div class="search-box">
            <span class="search-icon">🔍</span>
            <input
              v-model="searchQuery"
              type="text"
              placeholder="搜索日志关键词、PID、文件名..."
              class="search-input"
            />
            <button v-if="searchQuery" class="clear-search" @click="searchQuery = ''">✕</button>
          </div>
        </div>

        <div class="toolbar-right">
          <button
            class="btn-tool"
            :class="{ active: autoRefresh }"
            @click="toggleAutoRefresh"
            title="每 2 秒自动获取最新日志"
          >
            {{ autoRefresh ? '🟢 正在自动刷新' : '⚪ 自动刷新: 关' }}
          </button>

          <button class="btn-tool" :disabled="loading" @click="fetchLogs" title="立即获取最新日志">
            {{ loading ? '刷新中...' : '🔄 刷新' }}
          </button>

          <button class="btn-tool" @click="handleOpenDir" title="在 Windows 资源管理器中打开日志目录">
            📂 打开目录
          </button>

          <button class="btn-tool" @click="handleCopyAll" title="复制当前视图中所有日志">
            {{ copiedNotice ? '✅ 已复制!' : '📋 一键复制' }}
          </button>

          <button class="btn-tool danger" @click="handleClearLogs" title="清空全部日志">
            🗑️ 清空
          </button>
        </div>
      </div>

      <!-- 日志主体控制区 -->
      <div class="log-status-bar">
        <span class="line-count-badge">显示 <strong>{{ filteredLogs.length }}</strong> / 总共 {{ logs.length }} 行日志</span>
        <label class="auto-scroll-checkbox">
          <input type="checkbox" v-model="autoScroll" />
          <span>随新日志滚动到底部</span>
        </label>
      </div>

      <!-- 终端控制台容器 -->
      <div class="terminal-body" ref="logContainer">
        <div v-if="filteredLogs.length === 0" class="empty-logs">
          <span v-if="loading">正在加载日志中...</span>
          <span v-else>暂无匹配日志条目</span>
        </div>
        <div
          v-for="(line, index) in filteredLogs"
          :key="index"
          class="log-line"
          :class="getLineClass(line)"
        >
          <span class="line-no">{{ index + 1 }}</span>
          <span class="line-text">{{ line }}</span>
        </div>
      </div>

      <!-- 底部安全提示 -->
      <div class="modal-footer">
        <span class="footer-tip">
          🛡️ <strong>安全脱敏保护已激活</strong>：密码、2FA 密钥、认证 Token 已在落盘前自动执行脱敏过滤，日志中不包含任何账户明文凭证。
        </span>
        <button class="btn-primary" @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.log-modal-overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100vw;
  height: 100vh;
  background: rgba(10, 15, 29, 0.75);
  backdrop-filter: blur(6px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 9999;
  padding: 24px;
  box-sizing: border-box;
}

.log-modal-content {
  background: #0d1117;
  border: 1px solid #30363d;
  border-radius: 12px;
  width: 1000px;
  max-width: 95vw;
  height: 85vh;
  display: flex;
  flex-direction: column;
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.7);
  overflow: hidden;
  color: #c9d1d9;
}

.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  background: #161b22;
  border-bottom: 1px solid #30363d;
}

.header-title {
  display: flex;
  align-items: center;
  gap: 12px;
}

.header-icon {
  font-size: 24px;
}

.header-title h3 {
  margin: 0;
  font-size: 17px;
  font-weight: 600;
  color: #f0f6fc;
}

.header-meta {
  font-size: 12px;
  color: #8b949e;
  margin-top: 2px;
  display: block;
}

.header-meta code {
  background: #21262d;
  padding: 2px 6px;
  border-radius: 4px;
  font-family: Consolas, monospace;
}

.close-btn {
  background: transparent;
  border: none;
  color: #8b949e;
  font-size: 18px;
  cursor: pointer;
  padding: 6px;
  border-radius: 6px;
  transition: all 0.2s;
}

.close-btn:hover {
  background: #21262d;
  color: #f0f6fc;
}

.toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  padding: 10px 16px;
  background: #161b22;
  border-bottom: 1px solid #21262d;
  gap: 10px;
}

.toolbar-left,
.toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.filter-group {
  display: flex;
  align-items: center;
  gap: 6px;
}

.filter-label {
  font-size: 13px;
  color: #8b949e;
}

.select-input {
  background: #0d1117;
  border: 1px solid #30363d;
  color: #c9d1d9;
  border-radius: 6px;
  padding: 5px 10px;
  font-size: 13px;
  outline: none;
}

.search-box {
  position: relative;
  display: flex;
  align-items: center;
}

.search-icon {
  position: absolute;
  left: 8px;
  font-size: 13px;
  color: #8b949e;
  pointer-events: none;
}

.search-input {
  background: #0d1117;
  border: 1px solid #30363d;
  color: #c9d1d9;
  border-radius: 6px;
  padding: 5px 28px 5px 26px;
  font-size: 13px;
  width: 220px;
  outline: none;
}

.search-input:focus {
  border-color: #388bfd;
}

.clear-search {
  position: absolute;
  right: 6px;
  background: transparent;
  border: none;
  color: #8b949e;
  cursor: pointer;
}

.btn-tool {
  background: #21262d;
  border: 1px solid #30363d;
  color: #c9d1d9;
  padding: 5px 12px;
  border-radius: 6px;
  font-size: 12px;
  cursor: pointer;
  transition: all 0.2s;
  display: flex;
  align-items: center;
  gap: 4px;
}

.btn-tool:hover:not(:disabled) {
  background: #30363d;
  color: #f0f6fc;
}

.btn-tool:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.btn-tool.active {
  background: #1f6feb;
  border-color: #388bfd;
  color: #ffffff;
}

.btn-tool.danger:hover {
  background: #da3633;
  border-color: #f85149;
  color: #fff;
}

.log-status-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 16px;
  background: #090d13;
  border-bottom: 1px solid #21262d;
  font-size: 12px;
  color: #8b949e;
}

.auto-scroll-checkbox {
  display: flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
  user-select: none;
}

.terminal-body {
  flex: 1;
  background: #090d13;
  padding: 12px 16px;
  overflow-y: auto;
  font-family: Consolas, 'Courier New', monospace;
  font-size: 12.5px;
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-all;
}

.empty-logs {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: #8b949e;
}

.log-line {
  display: flex;
  gap: 12px;
  padding: 2px 0;
  border-radius: 3px;
}

.log-line:hover {
  background: #161b22;
}

.line-no {
  color: #484f58;
  user-select: none;
  min-width: 38px;
  text-align: right;
  font-size: 11px;
}

.line-text {
  flex: 1;
}

.line-error {
  color: #ff7b72;
  font-weight: 500;
}

.line-warn {
  color: #e3b341;
}

.line-info {
  color: #79c0ff;
}

.line-debug {
  color: #8b949e;
}

.modal-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 12px 20px;
  background: #161b22;
  border-top: 1px solid #30363d;
}

.footer-tip {
  font-size: 12px;
  color: #8b949e;
}

.footer-tip strong {
  color: #58a6ff;
}

.btn-primary {
  background: #238636;
  border: 1px solid #2ea043;
  color: #ffffff;
  padding: 6px 18px;
  border-radius: 6px;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s;
}

.btn-primary:hover {
  background: #2ea043;
}
</style>
