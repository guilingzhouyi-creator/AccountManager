<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick, watch } from 'vue';
import { api } from '../api';
import type { LogStats } from '../types';
import { copyToClipboard } from '../utils/clipboard';

const emit = defineEmits<{
  (e: 'close'): void;
}>();

type ActiveTab = 'RUNNING' | 'CRASH';

const activeTab = ref<ActiveTab>('RUNNING');
const crashLogContent = ref<string | null>(null);
const hasCrashLog = computed(() => !!crashLogContent.value && crashLogContent.value.trim().length > 0);

const logs = ref<string[]>([]);
const loading = ref(false);
const autoRefresh = ref(false);
const searchQuery = ref('');
const levelFilter = ref<'ALL' | 'ERROR' | 'WARN' | 'INFO' | 'DEBUG'>('ALL');
const moduleFilter = ref<'ALL' | 'OAUTH' | 'BROWSER' | 'PROXY' | 'VAULT' | 'PERF' | 'SYSTEM' | 'FE'>('ALL');
const lineLimit = ref<number>(300);
const currentLogLevel = ref<string>('INFO');
const autoScroll = ref(true);
const logContainer = ref<HTMLDivElement | null>(null);
const logStats = ref<LogStats | null>(null);
const copiedNotice = ref(false);
const copiedLineIndex = ref<number | null>(null);
const exportingDiag = ref(false);
const maintainingLogs = ref(false);
const maintenanceNotice = ref('');
let refreshTimer: number | null = null;
let copiedLineTimer: number | null = null;
let copiedAllTimer: number | null = null;

const errorCount = computed(() => {
  return logs.value.filter((l) => l.includes('[ERROR]') || l.includes('FATAL') || l.includes('PANIC')).length;
});

const warnCount = computed(() => {
  return logs.value.filter((l) => l.includes('[WARN ]') || l.includes('[WARN]')).length;
});

const copySingleLine = async (line: string, index: number) => {
  const ok = await copyToClipboard(line);
  if (ok) {
    copiedLineIndex.value = index;
    if (copiedLineTimer) clearTimeout(copiedLineTimer);
    copiedLineTimer = window.setTimeout(() => {
      copiedLineIndex.value = null;
      copiedLineTimer = null;
    }, 1500);
  }
};

const handleExportDiagnostic = async () => {
  exportingDiag.value = true;
  try {
    const reportText = await api.exportDiagnosticReport();
    const blob = new Blob([reportText], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    const nowStr = new Date().toISOString().slice(0, 19).replace(/[:.]/g, '-');
    a.href = url;
    a.download = `google_account_manager_diagnostic_${nowStr}.log`;
    a.click();
    URL.revokeObjectURL(url);
  } catch (err: unknown) {
    alert(err instanceof Error ? err.message : String(err));
  } finally {
    exportingDiag.value = false;
  }
};

const handleExportAgentDiagnostics = async () => {
  exportingDiag.value = true;
  try {
    const report = await api.getAgentDiagnostics();
    const jsonText = JSON.stringify(report, null, 2);
    const blob = new Blob([jsonText], { type: 'application/json;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    const nowStr = new Date().toISOString().slice(0, 19).replace(/[:.]/g, '-');
    a.href = url;
    a.download = `gam_agent_diagnostics_${nowStr}.json`;
    a.click();
    URL.revokeObjectURL(url);
  } catch (err: unknown) {
    alert(err instanceof Error ? err.message : String(err));
  } finally {
    exportingDiag.value = false;
  }
};

const fetchCrashLog = async () => {
  try {
    const crash = await api.getCrashLog();
    crashLogContent.value = crash;
  } catch (err) {
    console.error('获取崩溃日志异常:', err);
  }
};

const fetchLogLevel = async () => {
  try {
    const lvl = await api.getLogLevel();
    if (lvl) currentLogLevel.value = lvl.trim();
  } catch (err) {
    console.error('获取日志级别异常:', err);
  }
};

const handleLogLevelChange = async (event: Event) => {
  const target = event.target as HTMLSelectElement;
  const newLvl = target.value;
  try {
    await api.setLogLevel(newLvl);
    currentLogLevel.value = newLvl;
    await fetchLogs();
  } catch (err) {
    alert('设置日志级别失败: ' + err);
  }
};

const handleClearCrash = async () => {
  if (!confirm('确定清空崩溃堆栈记录 (crash.log)？')) return;
  try {
    await api.clearCrashLog();
    crashLogContent.value = null;
  } catch (err) {
    alert('清空崩溃记录失败: ' + err);
  }
};

const handleDownloadCurrentLog = () => {
  const isCrash = activeTab.value === 'CRASH';
  const content = isCrash
    ? (crashLogContent.value || '无崩溃记录')
    : filteredLogs.value.join('\n');
  const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  const nowStr = new Date().toISOString().slice(0, 19).replace(/[:.]/g, '-');
  a.href = url;
  a.download = isCrash
    ? `gam_crash_${nowStr}.log`
    : `gam_app_${nowStr}.log`;
  a.click();
  URL.revokeObjectURL(url);
};

const fetchLogs = async () => {
  loading.value = true;
  try {
    const [fetchedLogs, stats] = await Promise.all([
      api.getRecentLogs(lineLimit.value),
      api.getLogStats().catch(() => null),
    ]);
    logs.value = fetchedLogs || [];
    if (stats) {
      logStats.value = stats;
    }
    if (autoScroll.value && activeTab.value === 'RUNNING') {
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
    crashLogContent.value = null;
    await fetchLogs();
  } catch (err) {
    alert('清空日志失败: ' + err);
  }
};

const handleMaintainLogs = async () => {
  maintainingLogs.value = true;
  maintenanceNotice.value = '';
  try {
    const res = await api.maintainLogs();
    const savedKb = (res.saved_bytes / 1024).toFixed(1);
    maintenanceNotice.value = `压缩 ${res.compressed_files} 份 (省 ${savedKb} KB) · 清理 ${res.deleted_stale_files} 份过期`;
    await fetchLogs();
    window.setTimeout(() => {
      maintenanceNotice.value = '';
    }, 5000);
  } catch (err: unknown) {
    alert('日志压缩清理失败: ' + (err instanceof Error ? err.message : String(err)));
  } finally {
    maintainingLogs.value = false;
  }
};

const handleCopyAll = async () => {
  const text = activeTab.value === 'CRASH'
    ? (crashLogContent.value || '')
    : filteredLogs.value.join('\n');
  const ok = await copyToClipboard(text);
  if (ok) {
    copiedNotice.value = true;
    if (copiedAllTimer) clearTimeout(copiedAllTimer);
    copiedAllTimer = window.setTimeout(() => {
      copiedNotice.value = false;
      copiedAllTimer = null;
    }, 2000);
  } else {
    alert('复制失败，请手动选中复制');
  }
};

const toggleAutoRefresh = () => {
  autoRefresh.value = !autoRefresh.value;
  if (autoRefresh.value) {
    refreshTimer = window.setInterval(() => {
      fetchLogs();
      fetchCrashLog();
    }, 2000);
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
  if (moduleFilter.value !== 'ALL') {
    const modTag = `[${moduleFilter.value}]`;
    if (moduleFilter.value === 'SYSTEM') {
      list = list.filter((l) =>
        l.includes('[SYSTEM]')
        || l.includes('[SHIM]')
        || l.includes('[WATCHER]')
        || l.includes('[MAIN]')
        || l.includes('[SERVER]')
        || l.includes('[IPC]')
        || l.includes('[CRYPTO]')
      );
    } else if (moduleFilter.value === 'PROXY') {
      list = list.filter((l) => l.includes('[PROXY]') || l.includes('[PROXIES]'));
    } else {
      list = list.filter((l) => l.includes(modTag));
    }
  }
  if (searchQuery.value.trim()) {
    const q = searchQuery.value.toLowerCase().trim();
    list = list.filter((l) => l.toLowerCase().includes(q));
  }
  return list;
});

const crashLogLines = computed(() => {
  if (!crashLogContent.value) return [];
  return crashLogContent.value.split('\n');
});

const getLineClass = (line: string): string => {
  if (line.includes('[ERROR]') || line.includes('💥 [FATAL PANIC]') || line.includes('panic') || line.includes('PANIC')) return 'line-error';
  if (line.includes('[WARN ]') || line.includes('[WARN]')) return 'line-warn';
  if (line.includes('[INFO ]') || line.includes('[INFO]')) return 'line-info';
  if (line.includes('[DEBUG]')) return 'line-debug';
  return '';
};

function escapeHtml(str: string): string {
  return str
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function formatLineHtml(line: string, query: string): string {
  let escaped = escapeHtml(line);

  // 1. Highlight module tags with color badges
  escaped = escaped
    .replace(/\[OAUTH\]/g, '<span class="mod-badge mod-oauth">[OAUTH]</span>')
    .replace(/\[BROWSER\]/g, '<span class="mod-badge mod-browser">[BROWSER]</span>')
    .replace(/\[(PROXY|PROXIES)\]/g, '<span class="mod-badge mod-proxy">[$1]</span>')
    .replace(/\[VAULT\]/g, '<span class="mod-badge mod-vault">[VAULT]</span>')
    .replace(/\[PERF\]/g, '<span class="mod-badge mod-perf">[PERF]</span>')
    .replace(/\[(SYSTEM|SHIM|WATCHER|MAIN|SERVER|IPC|CRYPTO)\]/g, '<span class="mod-badge mod-system">[$1]</span>')
    .replace(/\[FE\]/g, '<span class="mod-badge mod-fe">[FE]</span>');

  // 2. Highlight level tags
  escaped = escaped
    .replace(/\[ERROR\]/g, '<span class="lvl-badge lvl-error">[ERROR]</span>')
    .replace(/\[WARN ?\]/g, '<span class="lvl-badge lvl-warn">[WARN]</span>')
    .replace(/\[INFO ?\]/g, '<span class="lvl-badge lvl-info">[INFO]</span>')
    .replace(/\[DEBUG\]/g, '<span class="lvl-badge lvl-debug">[DEBUG]</span>');

  // 3. Highlight search query if provided
  if (query.trim()) {
    const qEscaped = escapeHtml(query.trim());
    try {
      const regex = new RegExp(`(${qEscaped.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})`, 'gi');
      escaped = escaped.replace(regex, '<mark class="highlight-search">$1</mark>');
    } catch (_) {}
  }

  return escaped;
}

watch(lineLimit, () => {
  fetchLogs();
});

const handleKeydown = (e: KeyboardEvent) => {
  if (e.key === 'Escape' && !e.defaultPrevented) {
    e.preventDefault();
    emit('close');
  }
};

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
  fetchLogs();
  fetchCrashLog();
  fetchLogLevel();
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  if (refreshTimer) {
    clearInterval(refreshTimer);
  }
  if (copiedLineTimer) {
    clearTimeout(copiedLineTimer);
  }
  if (copiedAllTimer) {
    clearTimeout(copiedAllTimer);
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
            <div class="header-title-row">
              <h3>系统运行与排障日志中心</h3>
              <!-- 视图切换 Tab -->
              <div class="tab-switcher">
                <button
                  type="button"
                  class="tab-btn"
                  :class="{ active: activeTab === 'RUNNING' }"
                  @click="activeTab = 'RUNNING'"
                >
                  📋 运行日志 (app.log)
                </button>
                <button
                  type="button"
                  class="tab-btn crash-tab"
                  :class="{ active: activeTab === 'CRASH', 'has-crash': hasCrashLog }"
                  @click="activeTab = 'CRASH'"
                >
                  💥 崩溃记录 (crash.log)
                  <span v-if="hasCrashLog" class="tab-badge-dot" title="存在未处理的崩溃记录"></span>
                </button>
              </div>
            </div>
            <span class="header-meta" v-if="logStats">
              主日志: <strong>{{ logStats.size_mb }}</strong>
              <template v-if="logStats.total_dir_mb"> · 目录总计: <strong>{{ logStats.total_dir_mb }}</strong></template>
              <template v-if="(logStats.compressed_count ?? 0) > 0"> · 压缩归档: <strong>{{ logStats.compressed_count }}</strong></template>
              <template v-if="(logStats.suppressed_duplicates ?? 0) > 0"> · 冗余折叠: <strong>{{ logStats.suppressed_duplicates }}</strong></template>
              <template v-if="maintenanceNotice"> · <span style="color: #34d399;">{{ maintenanceNotice }}</span></template>
              | 路径: <code>{{ logStats.path }}</code>
            </span>
          </div>
        </div>
        <button class="close-btn" @click="emit('close')" title="关闭 (Esc)">✕</button>
      </div>

      <!-- 运行日志工具栏 -->
      <div v-if="activeTab === 'RUNNING'" class="toolbar">
        <div class="toolbar-left">
          <div class="filter-group">
            <span class="filter-label">级别:</span>
            <select v-model="levelFilter" class="select-input">
              <option value="ALL">全部级别 (All)</option>
              <option value="ERROR">🔴 错误 (ERROR)</option>
              <option value="WARN">🟠 警告 (WARN)</option>
              <option value="INFO">🔵 信息 (INFO)</option>
              <option value="DEBUG">🟣 调试 (DEBUG)</option>
            </select>
          </div>

          <div class="filter-group">
            <span class="filter-label">模块:</span>
            <select v-model="moduleFilter" class="select-input">
              <option value="ALL">全部模块 (All)</option>
              <option value="OAUTH">🛡️ OAuth 链路</option>
              <option value="BROWSER">🌐 指纹浏览器</option>
              <option value="PROXY">⚡ 代理链路</option>
              <option value="VAULT">🔒 保险箱安全</option>
              <option value="PERF">⚡ 性能探针</option>
              <option value="SYSTEM">💻 系统底层</option>
              <option value="FE">🎨 前端操作</option>
            </select>
          </div>

          <div class="filter-group">
            <span class="filter-label">行数:</span>
            <select v-model.number="lineLimit" class="select-input select-limit">
              <option :value="100">100 行</option>
              <option :value="300">300 行</option>
              <option :value="500">500 行</option>
              <option :value="1000">1000 行</option>
              <option :value="2000">2000 行</option>
            </select>
          </div>

          <div class="filter-group">
            <span class="filter-label" title="设置核心后台最小落盘输出级别">落盘级别:</span>
            <select :value="currentLogLevel" @change="handleLogLevelChange" class="select-input select-loglevel">
              <option value="DEBUG">DEBUG (详细)</option>
              <option value="INFO">INFO (常规)</option>
              <option value="WARN">WARN (精简)</option>
              <option value="ERROR">ERROR (仅错误)</option>
            </select>
          </div>

          <div class="search-box">
            <span class="search-icon">🔍</span>
            <input
              v-model="searchQuery"
              type="text"
              placeholder="搜索日志关键词、PID、模块..."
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
            title="每 2 秒自动获取最新日志与崩溃记录"
          >
            {{ autoRefresh ? '🟢 正在自动刷新' : '⚪ 自动刷新: 关' }}
          </button>

          <button class="btn-tool" :disabled="loading" @click="fetchLogs" title="立即获取最新日志">
            {{ loading ? '刷新中...' : '🔄 刷新' }}
          </button>

          <button class="btn-tool" @click="handleOpenDir" title="在 Windows 资源管理器中打开日志目录">
            📂 打开目录
          </button>

          <button class="btn-tool" @click="handleDownloadCurrentLog" title="下载当前日志文件到本地">
            💾 下载日志
          </button>

          <button
            class="btn-tool primary"
            :disabled="exportingDiag"
            @click="handleExportDiagnostic"
            title="一键打包系统运行环境与脱敏日志并保存为排障文件"
          >
            {{ exportingDiag ? '生成中...' : '📦 导出排障报告' }}
          </button>

          <button
            class="btn-tool"
            :disabled="exportingDiag"
            @click="handleExportAgentDiagnostics"
            title="导出结构化 JSON 诊断快照（gam-agent-diagnostics/v1），高度适合 AI Agent 分析排查"
          >
            {{ exportingDiag ? '生成中...' : '🤖 导出 Agent JSON' }}
          </button>

          <button class="btn-tool" @click="handleCopyAll" title="复制当前视图中所有日志">
            {{ copiedNotice ? '✅ 已复制!' : '📋 一键复制' }}
          </button>

          <button
            class="btn-tool"
            :disabled="maintainingLogs"
            @click="handleMaintainLogs"
            title="立即刷出重复日志折叠、压缩历史备份并清理过期/超配额日志"
          >
            {{ maintainingLogs ? '清理中...' : '🗜️ 压缩清理' }}
          </button>

          <button class="btn-tool danger" @click="handleClearLogs" title="清空全部日志">
            🗑️ 清空
          </button>
        </div>
      </div>

      <!-- 崩溃日志专用工具栏 -->
      <div v-else class="toolbar">
        <div class="toolbar-left">
          <span class="crash-status-indicator" :class="{ alert: hasCrashLog }">
            {{ hasCrashLog ? '⚠️ 存在系统未捕获 Panic 崩溃堆栈' : '✅ 暂无系统崩溃记录，运行状态优良' }}
          </span>
        </div>
        <div class="toolbar-right">
          <button class="btn-tool" @click="fetchCrashLog" title="重新获取崩溃记录">
            🔄 重新检查
          </button>
          <button v-if="hasCrashLog" class="btn-tool" @click="handleCopyAll" title="复制完整崩溃调用栈">
            {{ copiedNotice ? '✅ 已复制!' : '📋 复制崩溃报告' }}
          </button>
          <button v-if="hasCrashLog" class="btn-tool" @click="handleDownloadCurrentLog" title="下载崩溃日志文件">
            💾 下载 crash.log
          </button>
          <button v-if="hasCrashLog" class="btn-tool danger" @click="handleClearCrash" title="清理历史崩溃堆栈记录">
            🗑️ 清理崩溃记录
          </button>
        </div>
      </div>

      <!-- 日志主体控制区（仅运行日志模式展示） -->
      <div v-if="activeTab === 'RUNNING'" class="log-status-bar">
        <div class="status-metrics">
          <span class="line-count-badge">显示 <strong>{{ filteredLogs.length }}</strong> / {{ logs.length }} 行</span>
          <button
            v-if="errorCount > 0"
            type="button"
            class="metric-pill error"
            :class="{ active: levelFilter === 'ERROR' }"
            @click="levelFilter = levelFilter === 'ERROR' ? 'ALL' : 'ERROR'"
            title="点击切换仅显示 ERROR 错误日志"
          >
            🔴 {{ errorCount }} 错误
          </button>
          <button
            v-if="warnCount > 0"
            type="button"
            class="metric-pill warn"
            :class="{ active: levelFilter === 'WARN' }"
            @click="levelFilter = levelFilter === 'WARN' ? 'ALL' : 'WARN'"
            title="点击切换仅显示 WARN 警告日志"
          >
            🟠 {{ warnCount }} 警告
          </button>
        </div>
        <label class="auto-scroll-checkbox">
          <input type="checkbox" v-model="autoScroll" />
          <span>随新日志滚动到底部</span>
        </label>
      </div>

      <!-- 终端控制台容器: 运行日志视图 -->
      <div v-if="activeTab === 'RUNNING'" class="terminal-body" ref="logContainer">
        <div v-if="filteredLogs.length === 0" class="empty-logs">
          <span v-if="loading">正在加载日志中...</span>
          <span v-else>暂无匹配日志条目</span>
        </div>
        <div
          v-for="(line, index) in filteredLogs"
          :key="index"
          class="log-line"
          :class="getLineClass(line)"
          @click="copySingleLine(line, index)"
          title="点击复制此行日志"
        >
          <span class="line-no">{{ index + 1 }}</span>
          <span class="line-text" v-html="formatLineHtml(line, searchQuery)"></span>
          <span v-if="copiedLineIndex === index" class="copy-tag-tip">已复制</span>
        </div>
      </div>

      <!-- 崩溃记录视图 -->
      <div v-else class="terminal-body crash-terminal" ref="logContainer">
        <div v-if="!hasCrashLog" class="crash-empty-container">
          <div class="crash-empty-icon">🛡️</div>
          <div class="crash-empty-title">当前系统运行正常，未发生任何崩溃 (No Panics)</div>
          <div class="crash-empty-sub">
            系统内置了 Windows SEH / Rust Panic 捕获机制，一旦发生底层异常将自动完整转储至 <code>crash.log</code> 供诊断排障。
          </div>
        </div>
        <div v-else class="crash-content-container">
          <div class="crash-banner">
            <span class="crash-banner-title">⚠️ 系统崩溃回溯堆栈详情 (Panic Stacktrace)</span>
            <span class="crash-banner-desc">建议在排除故障后点击右上角“清理崩溃记录”以重置状态。</span>
          </div>
          <div
            v-for="(line, index) in crashLogLines"
            :key="index"
            class="log-line line-error"
            @click="copySingleLine(line, index)"
            title="点击复制此行"
          >
            <span class="line-no">{{ index + 1 }}</span>
            <span class="line-text">{{ line }}</span>
            <span v-if="copiedLineIndex === index" class="copy-tag-tip">已复制</span>
          </div>
        </div>
      </div>

      <!-- 底部安全提示 -->
      <div class="modal-footer">
        <span class="footer-tip">
          🛡️ <strong>安全脱敏保护已激活</strong>：密码、2FA 密钥、认证 Token 已在落盘前自动执行脱敏过滤，日志中不包含任何账户明文凭证。快捷键: <code>Esc</code> 关闭。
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
  border: 1px solid rgba(51, 65, 85, 0.6);
  border-radius: 12px;
  width: 1100px;
  max-width: 96vw;
  height: 88vh;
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
  padding: 14px 20px;
  background: #161b22;
  border-bottom: 1px solid #30363d;
}

.header-title {
  display: flex;
  align-items: center;
  gap: 12px;
}

.header-title-row {
  display: flex;
  align-items: center;
  gap: 16px;
  flex-wrap: wrap;
}

.header-icon {
  font-size: 24px;
}

.header-title h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
  color: #f0f6fc;
}

.tab-switcher {
  display: flex;
  background: #0d1117;
  border: 1px solid #30363d;
  border-radius: 6px;
  padding: 2px;
  gap: 2px;
}

.tab-btn {
  background: transparent;
  border: none;
  color: #8b949e;
  padding: 4px 10px;
  border-radius: 4px;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 6px;
  transition: all 0.15s ease;
}

.tab-btn:hover {
  color: #f0f6fc;
  background: rgba(255, 255, 255, 0.05);
}

.tab-btn.active {
  background: #21262d;
  color: #58a6ff;
  font-weight: 600;
}

.tab-btn.crash-tab.has-crash {
  color: #f85149;
}

.tab-badge-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #f85149;
  display: inline-block;
  box-shadow: 0 0 6px #f85149;
}

.header-meta {
  font-size: 11px;
  color: #8b949e;
  margin-top: 3px;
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
  padding: 6px 10px;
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
  padding: 8px 16px;
  background: #161b22;
  border-bottom: 1px solid #21262d;
  gap: 8px;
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
  gap: 5px;
}

.filter-label {
  font-size: 12px;
  color: #8b949e;
}

.select-input {
  background: #0d1117;
  border: 1px solid #30363d;
  color: #c9d1d9;
  border-radius: 6px;
  padding: 4px 8px;
  font-size: 12px;
  outline: none;
}

.select-limit {
  width: 85px;
}

.select-loglevel {
  width: 105px;
}

.search-box {
  position: relative;
  display: flex;
  align-items: center;
}

.search-icon {
  position: absolute;
  left: 8px;
  font-size: 12px;
  color: #8b949e;
  pointer-events: none;
}

.search-input {
  background: #0d1117;
  border: 1px solid #30363d;
  color: #c9d1d9;
  border-radius: 6px;
  padding: 4px 24px 4px 26px;
  font-size: 12px;
  width: 180px;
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
  font-size: 11px;
}

.crash-status-indicator {
  font-size: 13px;
  color: #3fb950;
  display: flex;
  align-items: center;
  gap: 6px;
}

.crash-status-indicator.alert {
  color: #f85149;
  font-weight: 600;
}

.btn-tool {
  background: #21262d;
  border: 1px solid #30363d;
  color: #c9d1d9;
  padding: 4px 10px;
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

.btn-tool.primary {
  background: #0284c7;
  border-color: #0369a1;
  color: #ffffff;
  font-weight: 600;
}

.btn-tool.primary:hover:not(:disabled) {
  background: #0369a1;
}

.log-status-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 16px;
  background: #090d13;
  border-bottom: 1px solid #21262d;
  font-size: 12px;
  color: #8b949e;
}

.status-metrics {
  display: flex;
  align-items: center;
  gap: 10px;
}

.metric-pill {
  border: none;
  border-radius: 10px;
  padding: 1px 8px;
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.metric-pill.error {
  background: rgba(248, 81, 73, 0.15);
  color: #ff7b72;
  border: 1px solid rgba(248, 81, 73, 0.3);
}

.metric-pill.error:hover,
.metric-pill.error.active {
  background: #da3633;
  color: #fff;
}

.metric-pill.warn {
  background: rgba(210, 153, 34, 0.15);
  color: #d29922;
  border: 1px solid rgba(210, 153, 34, 0.3);
}

.metric-pill.warn:hover,
.metric-pill.warn.active {
  background: #9e6a03;
  color: #fff;
}

.copy-tag-tip {
  font-size: 10px;
  background: #238636;
  color: #fff;
  padding: 0 6px;
  border-radius: 4px;
  margin-left: 8px;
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
  padding: 2px 4px;
  border-radius: 3px;
  cursor: pointer;
  align-items: baseline;
  transition: background 0.1s ease;
  content-visibility: auto;
  contain-intrinsic-size: 24px;
}

.log-line:hover {
  background: #161b22;
}

.line-no {
  color: #484f58;
  user-select: none;
  min-width: 42px;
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

/* 结构化模块徽章样式 */
:deep(.mod-badge) {
  display: inline-block;
  padding: 0 4px;
  margin-right: 4px;
  border-radius: 3px;
  font-size: 11px;
  font-weight: 600;
  line-height: 1.3;
}

:deep(.mod-oauth) {
  background: rgba(56, 189, 248, 0.15);
  color: #38bdf8;
  border: 1px solid rgba(56, 189, 248, 0.3);
}

:deep(.mod-browser) {
  background: rgba(52, 211, 153, 0.15);
  color: #34d399;
  border: 1px solid rgba(52, 211, 153, 0.3);
}

:deep(.mod-proxy) {
  background: rgba(251, 146, 60, 0.15);
  color: #fb923c;
  border: 1px solid rgba(251, 146, 60, 0.3);
}

:deep(.mod-vault) {
  background: rgba(250, 204, 21, 0.15);
  color: #facc15;
  border: 1px solid rgba(250, 204, 21, 0.3);
}

:deep(.mod-perf) {
  background: rgba(244, 114, 182, 0.15);
  color: #f472b6;
  border: 1px solid rgba(244, 114, 182, 0.3);
}

:deep(.mod-system) {
  background: rgba(148, 163, 184, 0.15);
  color: #94a3b8;
  border: 1px solid rgba(148, 163, 184, 0.3);
}

:deep(.mod-fe) {
  background: rgba(129, 140, 248, 0.15);
  color: #818cf8;
  border: 1px solid rgba(129, 140, 248, 0.3);
}

:deep(.lvl-badge) {
  font-weight: bold;
}

:deep(.lvl-error) {
  color: #ff7b72;
}

:deep(.lvl-warn) {
  color: #e3b341;
}

:deep(.lvl-info) {
  color: #79c0ff;
}

:deep(.lvl-debug) {
  color: #8b949e;
}

:deep(.highlight-search) {
  background: #d29922;
  color: #0d1117;
  font-weight: bold;
  padding: 0 2px;
  border-radius: 2px;
}

/* 崩溃视图样式 */
.crash-empty-container {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  text-align: center;
  padding: 40px;
}

.crash-empty-icon {
  font-size: 48px;
  margin-bottom: 16px;
}

.crash-empty-title {
  font-size: 16px;
  color: #3fb950;
  font-weight: 600;
  margin-bottom: 8px;
}

.crash-empty-sub {
  font-size: 13px;
  color: #8b949e;
  max-width: 500px;
  line-height: 1.6;
}

.crash-empty-sub code {
  background: #21262d;
  padding: 2px 6px;
  border-radius: 4px;
}

.crash-content-container {
  padding-bottom: 20px;
}

.crash-banner {
  background: rgba(248, 81, 73, 0.15);
  border: 1px solid rgba(248, 81, 73, 0.4);
  border-radius: 6px;
  padding: 10px 14px;
  margin-bottom: 14px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.crash-banner-title {
  color: #f85149;
  font-weight: 600;
  font-size: 13px;
}

.crash-banner-desc {
  color: #8b949e;
  font-size: 12px;
}

.modal-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 20px;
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

.footer-tip code {
  background: #21262d;
  padding: 1px 4px;
  border-radius: 3px;
}

.btn-primary {
  background: #238636;
  border: 1px solid #2ea043;
  color: #ffffff;
  padding: 5px 16px;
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
