<template>
  <header class="top-nav">
    <div class="nav-brand">
      <div class="nav-logo">🔐</div>
      <div>
        <div class="brand-title-row">
          <span class="brand-title">账号管理器</span>
          <span
            v-if="appVersion"
            class="brand-version-chip"
            :title="`版本号: ${appVersion.formatted_version}\n构建时间: ${appVersion.build_time}\nGit 提交: ${appVersion.git_hash}`"
          >
            {{ appVersion.formatted_version }}
          </span>
        </div>
        <div class="vault-info">
          <span class="status-dot"></span>
          <span class="vault-path mono" :title="vaultPath || ''">
            {{ shortVaultPath }}
          </span>
        </div>
      </div>
    </div>

    <!-- Agy Studio 联动状态药丸 -->
    <div
      ref="agyPillRef"
      class="agy-status-pill"
      :class="{ 'is-running': agyRunning }"
      @click="showAgyMenu = !showAgyMenu"
      title="点击管理 Agy Studio 联动分发器"
    >
      <span class="pulse-indicator"></span>
      <span class="agy-text">Agy Studio: {{ agyRunning ? '运行中' : '静默监听' }}</span>
      <span class="chevron">▾</span>

      <!-- Agy Studio 控制下拉菜单 -->
      <div v-if="showAgyMenu" class="agy-dropdown" @click.stop>
        <div class="dropdown-header">
          <span class="dd-title">Agy Studio 联动设置</span>
          <span class="dd-status">{{ agyRunning ? '🟢 进程活跃' : '⚪ 待命中' }}</span>
        </div>
        <p class="dd-desc">
          当 Agy Studio 发起 OAuth 登录授权时，由系统分发器自动拦截并唤醒本软件分配独立指纹与出口 IP。
        </p>
        <div class="dd-actions">
          <button class="dd-btn primary" @click="$emit('register-shim'); showAgyMenu = false">
            ⚙️ 注册 {{ isMacOSHost ? 'macOS' : 'Windows' }} 分发器
          </button>
          <button class="dd-btn" @click="$emit('unregister-shim'); showAgyMenu = false">
            注销分发器
          </button>
        </div>
      </div>
    </div>

    <!-- 搜索栏 -->
    <div class="search-bar">
      <span class="search-icon">🔍</span>
      <input
        type="text"
        :value="searchQuery"
        placeholder="搜索邮箱、名称、辅助邮箱、代理节点或备注..."
        @input="$emit('update:searchQuery', ($event.target as HTMLInputElement).value)"
      />
      <button v-if="searchQuery" class="clear-search" @click="$emit('update:searchQuery', '')">
        ×
      </button>
    </div>

    <!-- 全局 30s 倒计时指示 -->
    <div class="global-totp-ring" title="全局 2FA 口令刷新倒计时">
      <svg width="22" height="22">
        <circle
          stroke="rgba(255, 255, 255, 0.15)"
          stroke-width="2.5"
          fill="transparent"
          r="8"
          cx="11"
          cy="11"
        />
        <circle
          class="ring-progress"
          :stroke="globalCountdown <= 5 ? '#f43f5e' : '#38bdf8'"
          stroke-width="2.5"
          :stroke-dasharray="ringCircumference"
          :stroke-dashoffset="ringOffset"
          fill="transparent"
          r="8"
          cx="11"
          cy="11"
        />
      </svg>
      <span class="global-countdown mono">{{ globalCountdown }}s</span>
    </div>

    <!-- 工具栏按钮 -->
    <div class="nav-actions">
      <button class="btn-primary" @click="$emit('create-account')" title="智能识别剪贴板或手动输入添加账号">
        + 智能添加<span class="text-responsive"> / 粘贴</span>
      </button>
      <button class="btn-secondary" @click="$emit('open-proxy-env')" title="探测本机 Clash / Mihomo 代理环境">
        🌐 代理探测
      </button>
      <button class="btn-secondary" @click="$emit('open-export')" title="备份与恢复加密保险箱或 JSON 数据">
        📦 备份<span class="text-responsive"> / 导入</span>
      </button>
      <button class="btn-secondary" @click="$emit('open-logs')" title="查看系统运行日志与诊断信息">
        📋 日志
      </button>
      <select
        :value="autoLockMinutes"
        class="idle-lock-select"
        title="无操作自动锁定保险箱超时"
        @change="$emit('update:autoLockMinutes', Number(($event.target as HTMLSelectElement).value))"
      >
        <option :value="15">⏱️ 15分钟锁库</option>
        <option :value="30">⏱️ 30分钟锁库</option>
        <option :value="60">⏱️ 60分钟锁库</option>
        <option :value="0">⏱️ 不自动锁库</option>
      </select>
      <button class="btn-secondary btn-logout" @click="$emit('logout')" title="安全锁定保险箱并返回登录解锁页">
        🚪 退出<span class="text-responsive">到登录页</span>
      </button>
    </div>
  </header>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue';
import type { AppVersionInfo } from '../types';
import { formatDisplayPath } from '../utils/path';

const props = defineProps<{
  appVersion: AppVersionInfo | null;
  vaultPath: string | null;
  agyRunning: boolean;
  searchQuery: string;
  globalCountdown: number;
  autoLockMinutes: number;
}>();

defineEmits<{
  (e: 'update:searchQuery', val: string): void;
  (e: 'update:autoLockMinutes', val: number): void;
  (e: 'register-shim'): void;
  (e: 'unregister-shim'): void;
  (e: 'create-account'): void;
  (e: 'open-proxy-env'): void;
  (e: 'open-export'): void;
  (e: 'open-logs'): void;
  (e: 'logout'): void;
}>();

const showAgyMenu = ref(false);
const agyPillRef = ref<HTMLElement | null>(null);

const isMacOSHost =
  typeof navigator !== 'undefined' &&
  /Mac|Macintosh/i.test(`${navigator.platform || ''} ${navigator.userAgent || ''}`);

const shortVaultPath = computed(() => formatDisplayPath(props.vaultPath));

const ringRadius = 8;
const ringCircumference = 2 * Math.PI * ringRadius;
const ringOffset = computed(() => {
  const p = (30 - props.globalCountdown) / 30;
  return ringCircumference * p;
});

function handleClickOutside(e: Event) {
  if (!showAgyMenu.value) return;
  const target = e.target as Node | null;
  if (target && agyPillRef.value && !agyPillRef.value.contains(target)) {
    showAgyMenu.value = false;
  }
}

function handleEscape(e: KeyboardEvent) {
  if (e.key === 'Escape' && showAgyMenu.value && !e.defaultPrevented) {
    showAgyMenu.value = false;
  }
}

onMounted(() => {
  window.addEventListener('pointerdown', handleClickOutside, true);
  window.addEventListener('click', handleClickOutside, true);
  window.addEventListener('keydown', handleEscape);
});

onUnmounted(() => {
  window.removeEventListener('pointerdown', handleClickOutside, true);
  window.removeEventListener('click', handleClickOutside, true);
  window.removeEventListener('keydown', handleEscape);
});
</script>

<style scoped>
.top-nav {
  min-height: 64px;
  background: var(--bg-card, #1e293b);
  border-bottom: 1px solid var(--border-color, #334155);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px;
  gap: 16px;
  position: sticky;
  top: 0;
  z-index: 50;
  box-sizing: border-box;
}

.nav-brand {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-shrink: 0;
  white-space: nowrap;
}
.nav-logo {
  font-size: 1.8rem;
  flex-shrink: 0;
}
.brand-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  white-space: nowrap;
}

.brand-title {
  font-weight: 800;
  font-size: 0.95rem;
  letter-spacing: -0.3px;
  white-space: nowrap;
  background: linear-gradient(135deg, #38bdf8, #818cf8);
  -webkit-background-clip: text;
  -webkit-text-fill-color: transparent;
}

.brand-version-chip {
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
  white-space: nowrap;
  font-family: ui-monospace, Consolas, Monaco, monospace;
  font-size: 11px;
  font-weight: 700;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.12);
  border: 1px solid rgba(56, 189, 248, 0.35);
  border-radius: 9999px;
  padding: 1px 7px;
  line-height: 1.3;
  letter-spacing: 0.4px;
  user-select: none;
  cursor: default;
  transition: all 0.2s ease;
}

.brand-version-chip:hover {
  background: rgba(56, 189, 248, 0.22);
  border-color: rgba(56, 189, 248, 0.6);
  box-shadow: 0 0 8px rgba(56, 189, 248, 0.25);
}
.vault-info {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 0.72rem;
  color: #94a3b8;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 280px;
}
.status-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #10b981;
  box-shadow: 0 0 8px #10b981;
}

/* Agy Studio 联动状态药丸 */
.agy-status-pill {
  position: relative;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 20px;
  font-size: 0.72rem;
  color: #94a3b8;
  cursor: pointer;
  user-select: none;
  transition: all 0.2s ease;
  flex-shrink: 0;
  white-space: nowrap;
}
.agy-status-pill:hover {
  background: rgba(255, 255, 255, 0.08);
  border-color: #38bdf8;
}
.agy-status-pill.is-running {
  border-color: rgba(16, 185, 129, 0.4);
  background: rgba(16, 185, 129, 0.08);
  color: #34d399;
}
.agy-status-pill .pulse-indicator {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #64748b;
}
.agy-status-pill.is-running .pulse-indicator {
  background: #10b981;
  box-shadow: 0 0 6px #10b981;
}
.agy-status-pill .chevron {
  font-size: 0.65rem;
  opacity: 0.7;
}

.agy-dropdown {
  position: absolute;
  top: calc(100% + 10px);
  left: 0;
  min-width: 380px;
  max-width: min(440px, 92vw);
  width: max-content;
  background: #181825;
  border: 1px solid rgba(137, 180, 250, 0.25);
  border-radius: 12px;
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.7), 0 0 0 1px rgba(255, 255, 255, 0.05);
  padding: 16px 18px;
  z-index: 1000;
  cursor: default;
  white-space: normal;
  word-break: break-word;
  overflow-wrap: break-word;
  box-sizing: border-box;
}
.dropdown-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  margin-bottom: 10px;
  white-space: normal;
}
.dd-title {
  font-weight: 700;
  font-size: 0.88rem;
  color: #cdd6f4;
  white-space: nowrap;
}
.dd-status {
  font-size: 0.74rem;
  color: #a6adc8;
  white-space: nowrap;
  background: rgba(255, 255, 255, 0.05);
  padding: 2px 8px;
  border-radius: 6px;
}
.dd-desc {
  font-size: 0.78rem;
  line-height: 1.6;
  color: #a6adc8;
  margin: 0 0 14px;
  white-space: normal;
  word-break: break-word;
  overflow-wrap: break-word;
}
.dd-actions {
  display: flex;
  gap: 10px;
}
.dd-btn {
  flex: 1;
  padding: 8px 12px;
  border-radius: 8px;
  border: 1px solid #45475a;
  background: #313244;
  color: #cdd6f4;
  font-size: 0.76rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
  text-align: center;
}
.dd-btn:hover {
  background: #45475a;
}
.dd-btn.primary {
  background: #38bdf8;
  border-color: #38bdf8;
  color: #0f172a;
  font-weight: 600;
}
.dd-btn.primary:hover {
  background: #0284c7;
}

/* 搜索栏 */
.search-bar {
  flex: 1 1 140px;
  min-width: 110px;
  max-width: 420px;
  position: relative;
  display: flex;
  align-items: center;
}
.search-icon {
  position: absolute;
  left: 12px;
  font-size: 0.85rem;
  color: #64748b;
  pointer-events: none;
}
.search-bar input {
  width: 100%;
  background: rgba(15, 23, 42, 0.7);
  border: 1px solid var(--border-color, #334155);
  border-radius: 20px;
  padding: 8px 36px 8px 36px;
  color: #f8fafc;
  font-size: 0.85rem;
  transition: all 0.2s;
}
.search-bar input:focus {
  outline: none;
  border-color: #38bdf8;
  box-shadow: 0 0 0 2px rgba(56, 189, 248, 0.2);
}
.clear-search {
  position: absolute;
  right: 12px;
  background: none;
  border: none;
  color: #64748b;
  font-size: 1rem;
  cursor: pointer;
}

/* 全局倒计时圈 */
.global-totp-ring {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(15, 23, 42, 0.5);
  border: 1px solid var(--border-color, #334155);
  padding: 4px 10px;
  border-radius: 999px;
  font-size: 0.75rem;
  flex-shrink: 0;
  white-space: nowrap;
}
.ring-progress {
  transform: rotate(-90deg);
  transform-origin: 11px 11px;
  transition: stroke-dashoffset 0.3s;
}
.global-countdown {
  font-weight: 700;
  color: #38bdf8;
}

/* 导航操作 */
.nav-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
  white-space: nowrap;
}
.btn-primary {
  background: #0284c7;
  color: #fff;
  border: none;
  border-radius: 8px;
  padding: 8px 14px;
  font-size: 0.85rem;
  font-weight: 600;
  cursor: pointer;
  transition: background 0.2s;
}
.btn-primary:hover { background: #0369a1; }

.btn-secondary {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  border-radius: 8px;
  padding: 8px 12px;
  font-size: 0.82rem;
  cursor: pointer;
  transition: all 0.2s;
}
.btn-secondary:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
}
.btn-logout {
  background: rgba(244, 63, 94, 0.1) !important;
  border-color: rgba(244, 63, 94, 0.35) !important;
  color: #fda4af !important;
  font-weight: 500;
}
.btn-logout:hover {
  background: rgba(244, 63, 94, 0.22) !important;
  border-color: #f43f5e !important;
  color: #fff !important;
}
.idle-lock-select {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  border-radius: 8px;
  padding: 7px 8px;
  font-size: 0.78rem;
  cursor: pointer;
  outline: none;
  transition: all 0.2s;
}
.idle-lock-select:hover,
.idle-lock-select:focus {
  background: rgba(255, 255, 255, 0.1);
  border-color: #38bdf8;
  color: #fff;
}
.idle-lock-select option {
  background: #1e293b;
  color: #f8fafc;
}

.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }

@media (max-width: 1350px) {
  .top-nav {
    padding: 0 14px;
    gap: 12px;
  }
  .search-bar {
    max-width: 320px;
  }
  .nav-actions {
    gap: 6px;
  }
  .btn-primary, .btn-secondary {
    padding: 7px 11px;
    font-size: 0.8rem;
  }
}

@media (max-width: 1180px) {
  .top-nav {
    padding: 0 10px;
    gap: 8px;
  }
  .nav-logo {
    font-size: 1.5rem;
  }
  .brand-title {
    font-size: 0.88rem;
  }
  .vault-info {
    max-width: 190px;
  }
  .search-bar {
    min-width: 100px;
    max-width: 220px;
  }
  .text-responsive {
    display: none;
  }
  .btn-primary, .btn-secondary {
    padding: 6px 8px;
    font-size: 0.76rem;
  }
  .agy-status-pill {
    padding: 3px 8px;
    font-size: 0.68rem;
  }
}

@media (max-width: 980px) {
  .brand-version-chip {
    display: none;
  }
  .vault-info {
    max-width: 140px;
  }
  .search-bar input {
    font-size: 0.78rem;
    padding: 6px 28px;
  }
}
</style>
