<template>
  <div class="app-container">
    <!-- 未解锁时显示解锁/创建界面 -->
    <VaultUnlock
      v-if="!vaultStatus.is_unlocked"
      :has-pending-oauth="Boolean(pendingOAuthUrl)"
      @unlocked="handleUnlocked"
      @open-logs="showLogModal = true"
    />

    <!-- 解锁后主工作区 -->
    <div v-else class="workspace-layout">
      <!-- 顶栏导航 -->
      <header class="top-nav">
        <div class="nav-brand">
          <div class="nav-logo">🔐</div>
          <div>
            <div class="brand-title">Google & ChatGPT 智能账号管理器</div>
            <div class="vault-info">
              <span class="status-dot"></span>
              <span class="vault-path mono" :title="vaultStatus.vault_path || ''">
                {{ shortVaultPath }}
              </span>
            </div>
          </div>
        </div>

        <!-- Agy Studio 联动状态药丸 -->
        <div class="agy-status-pill" :class="{ 'is-running': agyRunning }" @click="showAgyMenu = !showAgyMenu" title="点击管理 Agy Studio 联动分发器">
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
              当 Agy Studio 发起 Google OAuth 时，由系统分发器自动拦截并唤醒本软件分配独立指纹与出口 IP。
            </p>
            <div class="dd-actions">
              <button class="dd-btn primary" @click="handleRegisterShim(); showAgyMenu = false">
                ⚙️ 注册 Windows 分发器
              </button>
              <button class="dd-btn" @click="handleUnregisterShim(); showAgyMenu = false">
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
            v-model="searchQuery"
            placeholder="搜索邮箱、名称、辅助邮箱、代理节点或备注..."
          />
          <button v-if="searchQuery" class="clear-search" @click="searchQuery = ''">×</button>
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
          <button class="btn-primary" @click="openCreateModal">
            + 智能添加 / 粘贴
          </button>
          <button class="btn-secondary" @click="openProxyEnvModal" title="探测本机 Clash / Mihomo 代理环境">
            🌐 代理探测
          </button>
          <button class="btn-secondary" @click="showExportModal = true">
            📦 备份 / 导入
          </button>
          <button class="btn-secondary" @click="showLogModal = true" title="查看系统运行日志与诊断信息">
            📋 日志
          </button>
          <button class="btn-secondary btn-lock" @click="handleLock" title="锁定并安全擦除内存密钥">
            🔒 锁定
          </button>
        </div>
      </header>

      <!-- 次级过滤与视图切换栏 -->
      <section class="toolbar-sub">
        <!-- 平台生态筛选 -->
        <div class="filter-group">
          <span class="filter-label">平台:</span>
          <div class="chip-group">
            <button
              v-for="p in platformTabs"
              :key="p.value"
              type="button"
              class="chip-btn"
              :class="{ active: selectedPlatform === p.value }"
              @click="selectedPlatform = p.value"
            >
              {{ p.label }}
              <span class="chip-count">{{ getPlatformCount(p.value) }}</span>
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
              @click="selectedStatus = s.value"
            >
              {{ s.label }}
            </button>
          </div>
        </div>

        <!-- 3 种视图模式切换 -->
        <div class="view-mode-selector">
          <button
            type="button"
            class="view-btn"
            :class="{ active: viewMode === 'compact' }"
            @click="setViewMode('compact')"
            title="紧凑卡片视图"
          >
            🗂️ 紧凑卡片
          </button>
          <button
            type="button"
            class="view-btn"
            :class="{ active: viewMode === 'full' }"
            @click="setViewMode('full')"
            title="完整详细卡片视图"
          >
            📑 完整卡片
          </button>
          <button
            type="button"
            class="view-btn"
            :class="{ active: viewMode === 'table' }"
            @click="setViewMode('table')"
            title="密集表格视图"
          >
            📊 密集表格
          </button>
        </div>
      </section>

      <!-- 主体内容区 -->
      <main class="main-content">
        <!-- 空数据提示 -->
        <div v-if="filteredAccounts.length === 0" class="empty-state">
          <div class="empty-icon">📂</div>
          <div v-if="accounts.length === 0" class="empty-title">当前保险箱暂无账号数据</div>
          <div v-else class="empty-title">没有找到匹配筛选条件的账号</div>
          <p class="empty-desc">
            {{ accounts.length === 0 ? '点击右上角「+ 智能添加 / 粘贴」快速录入或批量解析账号' : '请尝试更换搜索关键字或清除筛选' }}
          </p>
          <button v-if="accounts.length === 0" class="btn-primary" @click="openCreateModal">
            立即录入账号
          </button>
        </div>

        <!-- 表格视图 -->
        <AccountTable
          v-else-if="viewMode === 'table'"
          :accounts="filteredAccounts"
          @edit="openEditModal"
          @delete="confirmDelete"
          @open-proxy="openAccountProxyModal"
        />

        <!-- 卡片视图 (紧凑 / 完整) -->
        <div v-else class="accounts-grid" :class="{ 'grid-full': viewMode === 'full' }">
          <AccountCard
            v-for="acc in filteredAccounts"
            :key="acc.id"
            :account="acc"
            :mode="viewMode"
            @edit="openEditModal"
            @delete="confirmDelete"
            @open-proxy="openAccountProxyModal"
          />
        </div>
      </main>
    </div>

    <!-- 弹窗: 编辑/新增/智能粘贴 -->
    <AccountModal
      v-if="showAccountModal"
      :account="selectedAccount"
      @close="showAccountModal = false"
      @save="handleAccountSaved"
      @batch-save="handleBatchSaved"
    />

    <!-- 弹窗: 代理环境与节点绑定 -->
    <ProxyNodeModal
      v-if="showProxyModal && proxyTargetAccount"
      :account="proxyTargetAccount"
      @close="showProxyModal = false"
      @updated="handleProxyNodeUpdated"
      @launch="handleLaunchBrowserFromModal"
    />

    <!-- 弹窗: 离线备份导出/导入 -->
    <ExportImportModal
      v-if="showExportModal"
      @close="showExportModal = false"
      @toast="showToast"
      @refresh="loadAccounts"
    />

    <!-- 弹窗: Agy Studio OAuth 认证接管 -->
    <OAuthModal
      v-if="showOAuthModal && pendingOAuthUrl"
      :oauth-url="pendingOAuthUrl"
      :accounts="accounts"
      @close="handleCloseOAuthModal"
      @launch="handleLaunchOAuthFromModal"
    />

    <!-- 弹窗: 系统运行与排障日志 -->
    <LogViewerModal
      v-if="showLogModal"
      @close="showLogModal = false"
    />

    <!-- Toast 浮动提示 -->
    <transition name="fade">
      <div v-if="toastMessage" class="toast">
        {{ toastMessage }}
      </div>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, onMounted, onUnmounted } from 'vue';
import type { GoogleAccount, VaultStatus, ViewMode } from './types';
import { api } from './api';
import VaultUnlock from './components/VaultUnlock.vue';
import AccountCard from './components/AccountCard.vue';
import AccountTable from './components/AccountTable.vue';
import AccountModal from './components/AccountModal.vue';
import ProxyNodeModal from './components/ProxyNodeModal.vue';
import ExportImportModal from './components/ExportImportModal.vue';
import OAuthModal from './components/OAuthModal.vue';
import LogViewerModal from './components/LogViewerModal.vue';

const showLogModal = ref(false);

const vaultStatus = reactive<VaultStatus>({
  is_unlocked: false,
  vault_path: null,
  account_count: 0,
});

const accounts = ref<GoogleAccount[]>([]);
const searchQuery = ref('');
const selectedPlatform = ref('ALL');
const selectedStatus = ref('ALL');
const viewMode = ref<ViewMode>('compact');

const showAccountModal = ref(false);
const showExportModal = ref(false);
const showProxyModal = ref(false);
const showOAuthModal = ref(false);
const pendingOAuthUrl = ref<string | null>(null);
let oauthPollTimer: number | null = null;
const selectedAccount = ref<GoogleAccount | null>(null);
const proxyTargetAccount = ref<GoogleAccount | null>(null);

const agyRunning = ref(false);
const showAgyMenu = ref(false);
let agyStatusTimer: number | null = null;

async function refreshAgyStatus() {
  try {
    const res = await api.checkAgyStatus();
    agyRunning.value = Boolean(res.agy_running);
    if (res.has_pending_oauth && !pendingOAuthUrl.value) {
      checkPendingOAuth();
    }
  } catch {}
}

async function handleRegisterShim() {
  try {
    const res = await api.registerUrlShim();
    const msg = typeof res === 'string' ? res : ((res as { message?: string }).message || '已成功激活 Windows 分发器');
    showToast(msg);
  } catch (err: unknown) {
    showToast(`注册失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleUnregisterShim() {
  try {
    const res = await api.unregisterUrlShim();
    const msg = typeof res === 'string' ? res : ((res as { message?: string }).message || '已注销 Windows 分发器');
    showToast(msg);
  } catch (err: unknown) {
    showToast(`注销失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

const toastMessage = ref('');
let toastTimer: number | null = null;

// 全局 30 秒倒计时
const globalCountdown = ref(30);
let countdownTimer: number | null = null;
const ringRadius = 8;
const ringCircumference = 2 * Math.PI * ringRadius;
const ringOffset = computed(() => {
  const p = (30 - globalCountdown.value) / 30;
  return ringCircumference * p;
});

const platformTabs = [
  { label: '全部平台', value: 'ALL' },
  { label: 'Google', value: 'Google' },
  { label: 'ChatGPT', value: 'ChatGPT' },
  { label: '其它', value: 'Other' },
];

const statusTabs = [
  { label: '全部状态', value: 'ALL' },
  { label: '使用中', value: 'ACTIVE' },
  { label: '已停用', value: 'DEACTIVATED' },
];

const shortVaultPath = computed(() => {
  if (!vaultStatus.vault_path) return '未加载';
  const parts = vaultStatus.vault_path.split(/[\\/]/);
  return parts.length > 2 ? `.../${parts.slice(-2).join('/')}` : vaultStatus.vault_path;
});

function getPlatformCount(p: string) {
  if (p === 'ALL') return accounts.value.length;
  return accounts.value.filter((a) => (a.account_type || 'Google').toLowerCase() === p.toLowerCase()).length;
}

const filteredAccounts = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  return accounts.value.filter((a) => {
    // 1. 平台过滤
    if (selectedPlatform.value !== 'ALL') {
      if ((a.account_type || 'Google').toLowerCase() !== selectedPlatform.value.toLowerCase()) {
        return false;
      }
    }

    // 2. 状态过滤
    if (selectedStatus.value === 'ACTIVE' && a.deactivated_date) return false;
    if (selectedStatus.value === 'DEACTIVATED' && !a.deactivated_date) return false;

    // 3. 搜索匹配
    if (!q) return true;
    return (
      a.account_email.toLowerCase().includes(q) ||
      a.account_name.toLowerCase().includes(q) ||
      (a.recovery_email && a.recovery_email.toLowerCase().includes(q)) ||
      (a.recovery_phone && a.recovery_phone.toLowerCase().includes(q)) ||
      (a.proxy_node && a.proxy_node.toLowerCase().includes(q)) ||
      (a.notes && a.notes.toLowerCase().includes(q))
    );
  });
});

function setViewMode(mode: ViewMode) {
  viewMode.value = mode;
  localStorage.setItem('preferred_view_mode', mode);
}

function showToast(msg: string) {
  toastMessage.value = msg;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    toastMessage.value = '';
  }, 2200);
}

async function loadAccounts() {
  try {
    const list = await api.listAccounts();
    accounts.value = list;
    vaultStatus.account_count = list.length;
  } catch (err: unknown) {
    showToast(`读取账号列表失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function checkStatus() {
  try {
    const status = await api.getVaultStatus();
    Object.assign(vaultStatus, status);
    if (status.is_unlocked) {
      await loadAccounts();
    }
  } catch (err) {
    console.error('获取保险箱状态失败', err);
  }
}

function handleUnlocked(status: VaultStatus) {
  Object.assign(vaultStatus, status);
  loadAccounts();
  showToast('保险箱已成功解锁');
  checkPendingOAuth();
}

async function checkPendingOAuth() {
  try {
    const url = await api.getPendingOAuth();
    if (url) {
      if (pendingOAuthUrl.value !== url) {
        pendingOAuthUrl.value = url;
        api.logFromFrontend('info', '前端捕获到待处理的 OAuth 认证请求: ' + url, 'App');
      }
      if (vaultStatus.is_unlocked && !showOAuthModal.value) {
        showOAuthModal.value = true;
      }
    }
  } catch {}
}

function handleCloseOAuthModal() {
  showOAuthModal.value = false;
  api.clearPendingOAuth();
  pendingOAuthUrl.value = null;
}

async function handleLaunchOAuthFromModal(account: GoogleAccount, url: string) {
  try {
    api.logFromFrontend('info', `以独立指纹沙箱启动 OAuth 授权: ${account.account_email}`, 'App');
    await api.launchBrowser(account, undefined, url);
    showToast(`🚀 已为 [${account.account_email}] 启动独立指纹沙箱，请在浏览器中核对并点击授权同意`);
    showOAuthModal.value = false;
    api.clearPendingOAuth();
    pendingOAuthUrl.value = null;
  } catch (err: unknown) {
    const msg = err instanceof Error ? err.message : String(err);
    showToast(`启动失败: ${msg}`);
    api.logFromFrontend('error', `启动 OAuth 浏览器失败: ${msg}`, 'App');
  }
}

async function handleLock() {
  try {
    const status = await api.lockVault();
    Object.assign(vaultStatus, status);
    accounts.value = [];
    showToast('保险箱已安全锁定，内存已擦除');
  } catch (err: unknown) {
    showToast(`锁定失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

function openCreateModal() {
  selectedAccount.value = null;
  showAccountModal.value = true;
}

function openEditModal(account: GoogleAccount) {
  selectedAccount.value = account;
  showAccountModal.value = true;
}

function openAccountProxyModal(account: GoogleAccount) {
  proxyTargetAccount.value = account;
  showProxyModal.value = true;
}

function openProxyEnvModal() {
  if (accounts.value.length > 0) {
    proxyTargetAccount.value = accounts.value[0];
  } else {
    proxyTargetAccount.value = {
      id: '0',
      account_type: 'Google',
      account_email: 'proxy-probe@localhost',
      account_name: '本地代理环境探测',
      password: '',
      password_modified: false,
      recovery_email: '',
      recovery_phone: '',
      two_factor_secret: '',
      initial_two_factor_secret: '',
      twofa_modified: false,
      purchase_date: '',
      deactivated_date: '',
      reg_year: '',
      reg_region: '',
      notes: '',
      fp_config_json: '',
      proxy_url: '',
      proxy_node: '',
      node_locked: false,
      created_at: 0,
      updated_at: 0,
    };
  }
  showProxyModal.value = true;
}

async function handleAccountSaved(account: GoogleAccount) {
  try {
    if (account.id) {
      await api.updateAccount(account);
      showToast('账号更新成功');
    } else {
      await api.createAccount(account);
      showToast('账号创建成功');
    }
    showAccountModal.value = false;
    await loadAccounts();
  } catch (err: unknown) {
    showToast(`保存账号失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleBatchSaved(batch: Partial<GoogleAccount>[]) {
  try {
    const count = await api.batchImportAccounts(batch);
    showToast(`成功一键批量导入 ${count} 个账号！`);
    showAccountModal.value = false;
    await loadAccounts();
  } catch (err: unknown) {
    showToast(`批量导入失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

function handleProxyNodeUpdated(updated: GoogleAccount) {
  const idx = accounts.value.findIndex((a) => a.id === updated.id);
  if (idx !== -1) {
    accounts.value[idx] = updated;
  }
  showToast(`已更新代理节点: ${updated.proxy_node || '未配置'}`);
}

async function handleLaunchBrowserFromModal(account: GoogleAccount) {
  try {
    const res = await api.launchBrowser(account);
    if (res.ok) {
      showToast(`🚀 指纹浏览器已启动 (${res.profile_code})`);
    } else {
      showToast(`❌ 启动失败: ${res.error}`);
    }
  } catch (err: unknown) {
    showToast(`❌ 启动失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function confirmDelete(id: string) {
  const target = accounts.value.find((a) => a.id === id);
  const name = target ? target.account_name || target.account_email : '该账号';
  if (confirm(`确定要彻底删除账号「${name}」吗？此操作无法撤销！`)) {
    try {
      await api.deleteAccount(id);
      showToast('账号已从保险箱删除');
      await loadAccounts();
    } catch (err: unknown) {
      showToast(`删除失败: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
}

onMounted(() => {
  const savedMode = localStorage.getItem('preferred_view_mode') as ViewMode | null;
  if (savedMode && ['compact', 'full', 'table'].includes(savedMode)) {
    viewMode.value = savedMode;
  }

  checkStatus();
  checkPendingOAuth();
  oauthPollTimer = window.setInterval(checkPendingOAuth, 1500);

  refreshAgyStatus();
  agyStatusTimer = window.setInterval(refreshAgyStatus, 3000);

  // 监听 Tauri 原生跨进程唤醒与认证完成事件
  if (typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || '__TAURI__' in window)) {
    import('@tauri-apps/api/event').then(({ listen }) => {
      listen<string>('oauth-request', (event) => {
        if (event.payload) {
          pendingOAuthUrl.value = event.payload;
          if (vaultStatus.is_unlocked) {
            showOAuthModal.value = true;
          }
        }
      });
      listen<{ profile: string }>('oauth-finished', () => {
        showOAuthModal.value = false;
        pendingOAuthUrl.value = null;
        showToast('🎉 Agy Studio OAuth 认证成功完成！指纹沙箱已平稳退出');
        loadAccounts();
      });
    }).catch(() => {});
  }

  countdownTimer = window.setInterval(() => {
    const now = Math.floor(Date.now() / 1000);
    globalCountdown.value = 30 - (now % 30);
  }, 1000);
});

onUnmounted(() => {
  if (countdownTimer !== null) clearInterval(countdownTimer);
  if (toastTimer !== null) clearTimeout(toastTimer);
  if (oauthPollTimer !== null) clearInterval(oauthPollTimer);
  if (agyStatusTimer !== null) clearInterval(agyStatusTimer);
});
</script>

<style scoped>
.app-container {
  min-height: 100vh;
  background: var(--bg-main, #0f172a);
  color: var(--text-main, #f8fafc);
  display: flex;
  flex-direction: column;
}

.workspace-layout {
  display: flex;
  flex-direction: column;
  min-height: 100vh;
}

/* 顶栏 */
.top-nav {
  height: 64px;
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
}

.nav-brand {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 220px;
}
.nav-logo {
  font-size: 1.8rem;
}
.brand-title {
  font-weight: 800;
  font-size: 0.95rem;
  letter-spacing: -0.3px;
  background: linear-gradient(135deg, #38bdf8, #818cf8);
  -webkit-background-clip: text;
  -webkit-text-fill-color: transparent;
}
.vault-info {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 0.72rem;
  color: #94a3b8;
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
  top: calc(100% + 8px);
  left: 0;
  width: 290px;
  background: #181825;
  border: 1px solid #313244;
  border-radius: 12px;
  box-shadow: 0 12px 36px rgba(0, 0, 0, 0.6);
  padding: 14px;
  z-index: 1000;
  cursor: default;
}
.dropdown-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 6px;
}
.dd-title {
  font-weight: 700;
  font-size: 0.8rem;
  color: #cdd6f4;
}
.dd-status {
  font-size: 0.7rem;
  color: #a6adc8;
}
.dd-desc {
  font-size: 0.7rem;
  line-height: 1.4;
  color: #a6adc8;
  margin: 0 0 10px;
}
.dd-actions {
  display: flex;
  gap: 8px;
}
.dd-btn {
  flex: 1;
  padding: 6px 10px;
  border-radius: 6px;
  border: 1px solid #45475a;
  background: #313244;
  color: #cdd6f4;
  font-size: 0.7rem;
  cursor: pointer;
  transition: all 0.15s ease;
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
  flex: 1;
  max-width: 480px;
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
.btn-lock:hover {
  border-color: #f43f5e;
  color: #f43f5e;
}

/* 次级工具栏 */
.toolbar-sub {
  background: rgba(15, 23, 42, 0.4);
  border-bottom: 1px solid var(--border-color, #334155);
  padding: 8px 20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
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
}
.chip-group {
  display: flex;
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
}
.chip-btn.active {
  background: rgba(56, 189, 248, 0.12);
  border-color: rgba(56, 189, 248, 0.35);
  color: #38bdf8;
  font-weight: 600;
}
.chip-count {
  font-size: 0.65rem;
  background: rgba(255, 255, 255, 0.08);
  padding: 0 4px;
  border-radius: 999px;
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

/* 主体内容 */
.main-content {
  flex: 1;
  padding: 20px;
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 80px 20px;
  text-align: center;
}
.empty-icon { font-size: 3.5rem; margin-bottom: 12px; }
.empty-title { font-size: 1.15rem; font-weight: 700; color: #f8fafc; }
.empty-desc { font-size: 0.85rem; color: #64748b; margin-top: 6px; margin-bottom: 18px; }

.accounts-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  gap: 16px;
}
.accounts-grid.grid-full {
  grid-template-columns: repeat(auto-fill, minmax(380px, 1fr));
}

.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }

/* 浮动 Toast */
.toast {
  position: fixed;
  bottom: 24px;
  right: 24px;
  background: rgba(15, 23, 42, 0.95);
  border: 1px solid #38bdf8;
  color: #fff;
  padding: 10px 18px;
  border-radius: 8px;
  font-size: 0.88rem;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
  z-index: 2000;
}
.fade-enter-active, .fade-leave-active { transition: opacity 0.25s, transform 0.25s; }
.fade-enter-from, .fade-leave-to { opacity: 0; transform: translateY(10px); }
</style>
