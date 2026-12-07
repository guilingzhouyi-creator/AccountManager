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
            <div class="brand-title-row">
              <span class="brand-title">Google & ChatGPT 智能账号管理器</span>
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
              <span class="vault-path mono" :title="vaultStatus.vault_path || ''">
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
          <button class="btn-primary" @click="openCreateModal" title="智能识别剪贴板或手动输入添加账号">
            + 智能添加<span class="text-responsive"> / 粘贴</span>
          </button>
          <button class="btn-secondary" @click="openProxyEnvModal" title="探测本机 Clash / Mihomo 代理环境">
            🌐 代理探测
          </button>
          <button class="btn-secondary" @click="showExportModal = true" title="备份与恢复加密保险箱或 JSON 数据">
            📦 备份<span class="text-responsive"> / 导入</span>
          </button>
          <button class="btn-secondary" @click="showLogModal = true" title="查看系统运行日志与诊断信息">
            📋 日志
          </button>
          <select
            v-model.number="autoLockMinutes"
            class="idle-lock-select"
            title="无操作自动锁定保险箱超时"
          >
            <option :value="15">⏱️ 15分钟锁库</option>
            <option :value="30">⏱️ 30分钟锁库</option>
            <option :value="60">⏱️ 60分钟锁库</option>
            <option :value="0">⏱️ 不自动锁库</option>
          </select>
          <button class="btn-secondary btn-logout" @click="handleLogout" title="安全锁定保险箱并返回登录解锁页">
            🚪 退出<span class="text-responsive">到登录页</span>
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

        <!-- 自定义分组筛选 -->
        <div class="filter-group">
          <span class="filter-label">分组:</span>
          <div class="chip-group">
            <button
              type="button"
              class="chip-btn"
              :class="{ active: selectedGroup === 'ALL' }"
              @click="selectedGroup = 'ALL'"
            >
              全部分组
              <span class="chip-count">{{ accounts.length }}</span>
            </button>
            <GroupBadge
              v-if="ungroupedCount > 0"
              name="未分组"
              :is-ungrouped="true"
              :count="ungroupedCount"
              :active="selectedGroup === '__UNGROUPED__'"
              :interactive="true"
              size="md"
              @click="selectedGroup = '__UNGROUPED__'"
            />
            <GroupBadge
              v-for="grp in customGroupsWithCounts"
              :key="grp.name"
              :name="grp.name"
              :count="grp.count"
              :active="selectedGroup === grp.name"
              :interactive="true"
              size="md"
              @click="selectedGroup = grp.name"
            />
            <!-- 分组管理中心 -->
            <button
              type="button"
              class="chip-btn btn-manage-groups"
              @click="showGroupManagerModal = true"
              title="打开分组管理中心（新建、改名、解散分组）"
            >
              ⚙️ 管理分组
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

        <!-- OAuth 认证状态筛选 -->
        <div class="filter-group">
          <span class="filter-label">OAuth:</span>
          <div class="chip-group">
            <button
              type="button"
              class="chip-btn"
              :class="{ active: selectedOAuthFilter === 'ALL' }"
              @click="selectedOAuthFilter = 'ALL'"
            >
              全部
              <span class="chip-count">{{ accounts.length }}</span>
            </button>
            <button
              type="button"
              class="chip-btn chip-oauth unauth"
              :class="{ active: selectedOAuthFilter === 'UNAUTH' }"
              @click="selectedOAuthFilter = 'UNAUTH'"
              title="筛选尚未完成 Agy OAuth 认证的账号"
            >
              ⚪ 待认证
              <span class="chip-count">{{ unauthOAuthCount }}</span>
            </button>
            <button
              type="button"
              class="chip-btn chip-oauth authed"
              :class="{ active: selectedOAuthFilter === 'AUTHED' }"
              @click="selectedOAuthFilter = 'AUTHED'"
              title="筛选已完成 Agy OAuth 认证的账号"
            >
              🛡️ 已认证
              <span class="chip-count">{{ authedOAuthCount }}</span>
            </button>
          </div>
        </div>

        <!-- 排序方式选择器 -->
        <div class="filter-group sort-filter-group" ref="sortDropdownRef">
          <span class="filter-label">排序:</span>
          <div class="custom-sort-dropdown">
            <button
              type="button"
              class="sort-trigger-btn"
              :class="{ 'is-open': isSortMenuOpen }"
              @click.stop="isSortMenuOpen = !isSortMenuOpen"
              title="切换账号排列顺序"
            >
              <span class="sort-icon">{{ currentSortOption.icon }}</span>
              <span class="sort-text">{{ currentSortOption.label }}</span>
              <span class="sort-caret">▾</span>
            </button>

            <Teleport to="body">
              <transition name="popover-fade">
                <div
                  v-if="isSortMenuOpen"
                  ref="sortMenuRef"
                  class="sort-popover-menu"
                  :style="sortMenuStyle"
                  @click.stop
                >
                  <div class="sort-popover-header">
                    <span>选择列表排序规则</span>
                    <button
                      type="button"
                      class="btn-popover-close"
                      @click="isSortMenuOpen = false"
                    >
                      ✕
                    </button>
                  </div>
                  <div class="sort-popover-body">
                    <div
                      v-for="opt in SORT_OPTIONS"
                      :key="opt.value"
                      class="sort-popover-item"
                      :class="{ 'is-active': selectedSortMode === opt.value }"
                      @click="setSortMode(opt.value)"
                    >
                      <span class="opt-icon">{{ opt.icon }}</span>
                      <span class="opt-label">{{ opt.label }}</span>
                      <span v-if="selectedSortMode === opt.value" class="opt-check">✓</span>
                    </div>
                  </div>
                </div>
              </transition>
            </Teleport>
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
      <main class="main-content" :class="{ 'has-batch-bar': selectedAccountIds.size > 0 }">
        <!-- 空数据提示 -->
        <div v-if="filteredAccounts.length === 0" class="empty-state">
          <div class="empty-icon">📂</div>
          <div v-if="accounts.length === 0" class="empty-title">当前保险箱暂无账号数据</div>
          <div v-else class="empty-title">没有找到匹配筛选条件的账号</div>
          <p class="empty-desc">
            {{
              accounts.length === 0
                ? '点击右上角「+ 智能添加 / 粘贴」快速录入或批量解析账号'
                : '请尝试更换搜索关键字或清除筛选'
            }}
          </p>
          <button v-if="accounts.length === 0" class="btn-primary" @click="openCreateModal">
            立即录入账号
          </button>
          <button v-else type="button" class="btn-secondary" @click="resetAllFilters">
            🔄 清除所有筛选与搜索
          </button>
        </div>

        <!-- 表格视图 -->
        <AccountTable
          v-else-if="viewMode === 'table'"
          :accounts="filteredAccounts"
          :selected-ids="selectedAccountIds"
          :existing-groups="existingGroupNames"
          :sort-mode="selectedSortMode"
          :countdown="globalCountdown"
          :selection-epoch="selectionEpoch"
          @sort-change="setSortMode"
          @edit="openEditModal"
          @delete="confirmDelete"
          @open-proxy="openAccountProxyModal"
          @filter-group="handleFilterGroup"
          @toggle-select="handleToggleSelect"
          @toggle-select-all="handleToggleSelectAll"
          @invert-select="handleInvertSelection"
          @select-range="handleSelectRange"
          @toggle-oauth="handleToggleAccountOAuth"
          @quick-update-group="handleQuickUpdateGroup"
          @open-group-manager="showGroupManagerModal = true"
        />

        <!-- 卡片视图 (紧凑 / 完整) -->
        <div v-else class="accounts-grid" :class="{ 'grid-full': viewMode === 'full' }">
          <AccountCard
            v-for="acc in filteredAccounts"
            :key="acc.id"
            :account="acc"
            :mode="viewMode"
            :countdown="globalCountdown"
            :selected="selectedAccountIds.has(acc.id)"
            :existing-groups="existingGroupNames"
            @edit="openEditModal"
            @delete="confirmDelete"
            @open-proxy="openAccountProxyModal"
            @filter-group="handleFilterGroup"
            @toggle-select="handleToggleSelect"
            @toggle-oauth="handleToggleAccountOAuth"
            @quick-update-group="handleQuickUpdateGroup"
            @open-group-manager="showGroupManagerModal = true"
          />
        </div>
      </main>
    </div>

    <!-- 底部悬浮批量操作栏 -->
    <transition name="slide-up">
      <div
        v-if="vaultStatus.is_unlocked && selectedAccountIds.size > 0"
        class="batch-action-bar"
      >
        <div class="batch-bar-left">
          <span class="batch-count-tag">
            已选 <strong>{{ selectedAccountIds.size }}</strong> 个账号
          </span>
          <span
            v-if="hiddenSelectedCount > 0"
            class="batch-hidden-hint"
            title="有部分已选账号被当前搜索或筛选条件隐藏，批量操作将作用于全部已选账号"
          >
            (含筛选外 {{ hiddenSelectedCount }} 个)
          </span>
          <button type="button" class="btn-batch-link" @click="handleSelectAllFiltered">
            全选当前筛选 ({{ filteredAccounts.length }})
          </button>
          <button
            type="button"
            class="btn-batch-link"
            @click="handleInvertSelection"
            title="反选当前筛选 (快捷键: Ctrl+I)"
          >
            ⇄ 反选
          </button>
          <button type="button" class="btn-batch-link" @click="clearSelection">
            取消选择
          </button>
        </div>
        <div class="batch-bar-actions">
          <button
            type="button"
            class="btn-batch-rename"
            @click="showBatchRenameModal = true"
            title="依据「XXX分组」与「XX1, XX2...」规范批量重命名与归组"
          >
            ✏️ 批量重命名 / 归组 ({{ selectedAccountIds.size }})
          </button>
          <div class="batch-group-selector">
            <span class="batch-selector-label">🏷️ 批量设置分组:</span>
            <AccountGroupSelect
              mode="button"
              placement="top"
              placeholder="选择目标分组..."
              :existing-groups="existingGroupNames"
              @change="handleBatchAssignGroup"
              @open-manager="showGroupManagerModal = true"
            />
          </div>
          <button type="button" class="btn-batch-oauth authed" @click="handleBatchSetOAuth(true)">
            🛡️ 批量标为已认证
          </button>
          <button type="button" class="btn-batch-oauth unauth" @click="handleBatchSetOAuth(false)">
            ⚪ 批量标为待认证
          </button>
          <button type="button" class="btn-batch-delete" @click="handleBatchDelete">
            🗑️ 批量删除 ({{ selectedAccountIds.size }})
          </button>
        </div>
      </div>
    </transition>

    <!-- 弹窗: 编辑/新增/智能粘贴 -->
    <AccountModal
      v-if="showAccountModal"
      :account="selectedAccount"
      :existing-groups="existingGroupNames"
      :accounts="accounts"
      :busy="accountModalBusy"
      @close="showAccountModal = false"
      @save="handleAccountSaved"
      @batch-save="handleBatchSaved"
      @open-group-manager="showGroupManagerModal = true"
    />

    <!-- 弹窗: 批量重命名与归组规范化 -->
    <BatchRenameModal
      v-if="showBatchRenameModal"
      :accounts="accounts"
      :selected-ids="Array.from(selectedAccountIds)"
      :existing-groups="existingGroupNames"
      :initial-group="selectedGroup"
      :busy="batchRenameBusy"
      @close="showBatchRenameModal = false"
      @apply="handleBatchRenameApply"
    />

    <!-- 弹窗: 分组管理中心 -->
    <GroupManagerModal
      v-if="showGroupManagerModal"
      :accounts="accounts"
      @close="showGroupManagerModal = false"
      @refresh="loadAccounts"
      @filter="handleFilterGroup"
      @group-renamed="handleGroupRenamed"
      @toast="showToast"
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
      :existing-groups="existingGroupNames"
      :accounts="accounts"
      @close="showExportModal = false"
      @toast="showToast"
      @refresh="loadAccounts"
    />

    <!-- 弹窗: Agy Studio OAuth 认证接管 -->
    <OAuthModal
      v-if="showOAuthModal && pendingOAuthUrl"
      :oauth-url="pendingOAuthUrl"
      :accounts="accounts"
      :busy="oauthLaunchBusy"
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
      <div
        v-if="toastMessage"
        class="toast"
        :class="{
          'toast-above-batch': vaultStatus.is_unlocked && selectedAccountIds.size > 0,
        }"
      >
        {{ toastMessage }}
      </div>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, watch, nextTick, onMounted, onUnmounted } from 'vue';
import type { GoogleAccount, VaultStatus, ViewMode, SortMode, AppVersionInfo } from './types';
import { api } from './api';
import { SORT_OPTIONS, sortAccounts } from './utils/sort';
import { formatDisplayPath } from './utils/path';
import { clearSensitiveClipboardNow } from './utils/clipboard';
import VaultUnlock from './components/VaultUnlock.vue';
import AccountCard from './components/AccountCard.vue';
import AccountTable from './components/AccountTable.vue';
import AccountModal from './components/AccountModal.vue';
import ProxyNodeModal from './components/ProxyNodeModal.vue';
import ExportImportModal from './components/ExportImportModal.vue';
import OAuthModal from './components/OAuthModal.vue';
import LogViewerModal from './components/LogViewerModal.vue';
import GroupManagerModal from './components/GroupManagerModal.vue';
import GroupBadge from './components/GroupBadge.vue';
import AccountGroupSelect from './components/AccountGroupSelect.vue';
import BatchRenameModal from './components/BatchRenameModal.vue';
import {
  computeInvertedSelection,
  pruneSelectedIds,
  countHiddenSelected,
} from './utils/selection';
import { computePopoverPosition } from './utils/popover';
import {
  normalizeGroupName,
  extractGroupPrefix,
  batchGenerateGroupAliases,
} from './utils/group-helper';

const appVersion = ref<AppVersionInfo | null>(null);
const showLogModal = ref(false);
const showGroupManagerModal = ref(false);
const showBatchRenameModal = ref(false);
const selectedAccountIds = ref<Set<string>>(new Set());
const selectionEpoch = ref(0);
const persistentGroups = ref<string[]>([]);

const AUTO_LOCK_STORAGE_KEY = 'vault_auto_lock_minutes';
const DEFAULT_AUTO_LOCK_MINUTES = 15;
const parsedAutoLock = Number.parseInt(localStorage.getItem(AUTO_LOCK_STORAGE_KEY) || '', 10);
const autoLockMinutes = ref<number>(
  Number.isFinite(parsedAutoLock) && [0, 15, 30, 60].includes(parsedAutoLock)
    ? parsedAutoLock
    : DEFAULT_AUTO_LOCK_MINUTES
);
let lastUserActivityAt = Date.now();
let idleAutoLockTimer: number | null = null;

watch(autoLockMinutes, (val) => {
  localStorage.setItem(AUTO_LOCK_STORAGE_KEY, String(val));
  lastUserActivityAt = Date.now();
});

function recordUserActivity() {
  lastUserActivityAt = Date.now();
}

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
const selectedSortMode = ref<SortMode>(
  (localStorage.getItem('preferred_sort_mode') as SortMode) || 'group'
);
const isSortMenuOpen = ref(false);
const sortDropdownRef = ref<HTMLElement | null>(null);
const sortMenuRef = ref<HTMLElement | null>(null);
const sortMenuStyle = ref<Record<string, string>>({});
const agyPillRef = ref<HTMLElement | null>(null);
const selectedOAuthFilter = ref<'ALL' | 'UNAUTH' | 'AUTHED'>('ALL');

function setSortMode(mode: SortMode) {
  selectedSortMode.value = mode;
  localStorage.setItem('preferred_sort_mode', mode);
  isSortMenuOpen.value = false;
}

const currentSortOption = computed(() => {
  return SORT_OPTIONS.find((o) => o.value === selectedSortMode.value) || SORT_OPTIONS[0];
});

function updateSortMenuPosition() {
  if (!sortDropdownRef.value) return;
  const trigger = sortDropdownRef.value.querySelector('.sort-trigger-btn') || sortDropdownRef.value;
  const rect = trigger.getBoundingClientRect();
  if (rect.width === 0 && rect.height === 0) return;

  const menuWidth = sortMenuRef.value?.offsetWidth || 256;
  const layout = computePopoverPosition(
    rect,
    { width: window.innerWidth, height: window.innerHeight },
    {
      preferredPlacement: 'bottom',
      menuWidth,
      estimatedHeight: sortMenuRef.value?.offsetHeight || 280,
      gap: 6,
      viewportMargin: 12,
      minMaxHeight: 160,
    }
  );

  const style: Record<string, string> = {
    position: 'fixed',
    left: `${layout.left}px`,
    maxHeight: `${layout.maxHeight}px`,
    zIndex: '10050',
  };
  if (layout.placement === 'top' && layout.bottom !== undefined) {
    style.bottom = `${layout.bottom}px`;
    style.top = 'auto';
  } else if (layout.top !== undefined) {
    style.top = `${layout.top}px`;
    style.bottom = 'auto';
  }
  sortMenuStyle.value = style;
}

watch(isSortMenuOpen, (open) => {
  if (open) {
    updateSortMenuPosition();
    nextTick(() => {
      updateSortMenuPosition();
    });
  }
});

function handleSortScrollOrResize() {
  if (!isSortMenuOpen.value || !sortDropdownRef.value) return;
  const rect = sortDropdownRef.value.getBoundingClientRect();
  if (rect.bottom < 0 || rect.top > window.innerHeight) {
    isSortMenuOpen.value = false;
    return;
  }
  updateSortMenuPosition();
}

function handleClickOutside(e: Event) {
  if (!isSortMenuOpen.value && !showAgyMenu.value) return;
  const target = e.target as Node | null;
  if (!target) return;
  if (
    isSortMenuOpen.value &&
    (!sortDropdownRef.value || !sortDropdownRef.value.contains(target)) &&
    (!sortMenuRef.value || !sortMenuRef.value.contains(target))
  ) {
    isSortMenuOpen.value = false;
  }
  if (showAgyMenu.value && agyPillRef.value && !agyPillRef.value.contains(target)) {
    showAgyMenu.value = false;
  }
}

const showAccountModal = ref(false);
const showExportModal = ref(false);
const showProxyModal = ref(false);
const showOAuthModal = ref(false);
const accountModalBusy = ref(false);
const batchRenameBusy = ref(false);
const oauthLaunchBusy = ref(false);

const isAnyModalOpen = computed(() => {
  return (
    showAccountModal.value ||
    showGroupManagerModal.value ||
    showExportModal.value ||
    showProxyModal.value ||
    showOAuthModal.value ||
    showLogModal.value ||
    showBatchRenameModal.value
  );
});

watch(isAnyModalOpen, (isOpen) => {
  if (typeof document !== 'undefined') {
    document.body.style.overflow = isOpen ? 'hidden' : '';
  }
});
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
    const msg = await api.registerUrlShim();
    showToast(msg || '已成功激活 Windows 分发器');
  } catch (err: unknown) {
    showToast(`注册失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleUnregisterShim() {
  try {
    const msg = await api.unregisterUrlShim();
    showToast(msg || '已注销 Windows 分发器');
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

const authedOAuthCount = computed(() => accounts.value.filter((a) => Boolean(a.oauth_authorized)).length);
const unauthOAuthCount = computed(() => accounts.value.filter((a) => !a.oauth_authorized).length);

const selectedGroup = ref<string>('ALL');

// 真实自定义分组列表（包含空账号的显式持久化分组与已分配给账号的分组）
const customGroupsWithCounts = computed(() => {
  const allSet = new Set<string>(persistentGroups.value);
  for (const acc of accounts.value) {
    const g = (acc.group && acc.group.trim()) || '';
    if (g) allSet.add(g);
  }
  const counts: Record<string, number> = {};
  for (const name of allSet) {
    counts[name] = 0;
  }
  for (const acc of accounts.value) {
    const g = (acc.group && acc.group.trim()) || '';
    if (g && counts[g] !== undefined) {
      counts[g] += 1;
    }
  }
  return Array.from(allSet).map((name) => ({
    name,
    count: counts[name] || 0,
  }));
});

const ungroupedCount = computed(() => {
  return accounts.value.filter((a) => !a.group || !a.group.trim()).length;
});

const existingGroupNames = computed(() => {
  return customGroupsWithCounts.value.map((g) => g.name);
});

const hiddenSelectedCount = computed(() => {
  return countHiddenSelected(
    selectedAccountIds.value,
    filteredAccounts.value.map((a) => a.id)
  );
});

function handleFilterGroup(groupName: string) {
  selectedGroup.value = groupName;
  showToast(`已筛选分组: ${groupName === '__UNGROUPED__' ? '未分组' : groupName}`);
}

function handleGroupRenamed(oldName: string, newName: string) {
  if (selectedGroup.value === oldName) {
    selectedGroup.value = newName;
  }
}

function resetAllFilters() {
  searchQuery.value = '';
  selectedPlatform.value = 'ALL';
  selectedGroup.value = 'ALL';
  selectedStatus.value = 'ALL';
  selectedOAuthFilter.value = 'ALL';
}

function handleToggleSelect(id: string) {
  const next = new Set(selectedAccountIds.value);
  if (next.has(id)) {
    next.delete(id);
  } else {
    next.add(id);
  }
  selectedAccountIds.value = next;
}

function handleSelectRange(rangeIds: string[], willSelect: boolean) {
  const next = new Set(selectedAccountIds.value);
  for (const id of rangeIds) {
    if (willSelect) {
      next.add(id);
    } else {
      next.delete(id);
    }
  }
  selectedAccountIds.value = next;
}

function handleInvertSelection() {
  const currentFilteredIds = filteredAccounts.value.map((a) => a.id);
  selectedAccountIds.value = computeInvertedSelection(
    selectedAccountIds.value,
    currentFilteredIds
  );
  selectionEpoch.value += 1;
}

function handleToggleSelectAll() {
  const currentFilteredIds = filteredAccounts.value.map((a) => a.id);
  const isAllSelected =
    currentFilteredIds.length > 0 &&
    currentFilteredIds.every((id) => selectedAccountIds.value.has(id));
  const next = new Set(selectedAccountIds.value);
  if (isAllSelected) {
    for (const id of currentFilteredIds) {
      next.delete(id);
    }
  } else {
    for (const id of currentFilteredIds) {
      next.add(id);
    }
  }
  selectedAccountIds.value = next;
  selectionEpoch.value += 1;
}

function handleSelectAllFiltered() {
  const next = new Set(selectedAccountIds.value);
  for (const a of filteredAccounts.value) {
    next.add(a.id);
  }
  selectedAccountIds.value = next;
  selectionEpoch.value += 1;
}

function clearSelection() {
  selectedAccountIds.value = new Set();
  selectionEpoch.value += 1;
}

async function handleBatchRenameApply(
  payload: Array<{ id: string; newName: string; newGroup?: string }>
) {
  batchRenameBusy.value = true;
  try {
    const idMap = new Map(payload.map((p) => [p.id, p]));
    const updatedAccounts: GoogleAccount[] = [];

    for (const acc of accounts.value) {
      const match = idMap.get(acc.id);
      if (match) {
        updatedAccounts.push({
          ...acc,
          account_name: match.newName,
          group: match.newGroup !== undefined ? match.newGroup : acc.group,
        });
      }
    }

    const updatedCount = await api.batchUpdateAccounts(updatedAccounts);
    showToast(`🎉 成功将 ${updatedCount} 个账号批量重命名并归组！`);
    showBatchRenameModal.value = false;
    clearSelection();
    await loadAccounts();
  } catch (err: unknown) {
    showToast(`批量重命名失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    batchRenameBusy.value = false;
  }
}

async function handleBatchAssignGroup(targetGroup: string) {
  if (selectedAccountIds.value.size === 0) return;
  const finalGroup = targetGroup === '__UNGROUPED__' ? '' : normalizeGroupName(targetGroup);

  try {
    const ids = Array.from(selectedAccountIds.value);
    if (finalGroup) {
      const prefix = extractGroupPrefix(finalGroup);
      const confirmMsg =
        `已选择分组「${finalGroup}」。\n\n` +
        `是否同时按「${prefix}1, ${prefix}2...」规范为所选 ${ids.length} 个账号批量重命名？\n\n` +
        `【确定】：同时更新别名为 ${prefix}1, ${prefix}2... 并归组\n` +
        `【取消】：仅设置分组，保留原别名`;
      const shouldRename = window.confirm(confirmMsg);
      if (shouldRename) {
        const selectedObjs = accounts.value.filter((a) => selectedAccountIds.value.has(a.id));
        const renamedItems = batchGenerateGroupAliases(selectedObjs, accounts.value, finalGroup);
        await handleBatchRenameApply(renamedItems);
        return;
      }
    }

    const count = await api.batchSetAccountGroup(ids, finalGroup);
    showToast(`🎉 成功为 ${count} 个账号设置分组:「${finalGroup || '未分组'}」！`);
    clearSelection();
    await loadAccounts();
  } catch (err: unknown) {
    showToast(`批量分配分组失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleBatchSetOAuth(targetState: boolean) {
  if (selectedAccountIds.value.size === 0) return;
  try {
    const now = Date.now();
    const toUpdate: GoogleAccount[] = [];
    for (const acc of accounts.value) {
      if (selectedAccountIds.value.has(acc.id) && Boolean(acc.oauth_authorized) !== targetState) {
        toUpdate.push({
          ...acc,
          oauth_authorized: targetState,
          oauth_authorized_at: targetState ? now : 0,
        });
      }
    }

    const label = targetState ? '🛡️ 已完成 OAuth' : '⚪ 待认证';
    if (toUpdate.length === 0) {
      showToast(`所选账号均已处于「${label}」状态`);
      return;
    }

    const updatedCount = await api.batchUpdateAccounts(toUpdate);
    const updatedMap = new Map(toUpdate.map((item) => [item.id, item]));
    accounts.value = accounts.value.map((acc) => updatedMap.get(acc.id) || acc);
    showToast(`成功将 ${updatedCount} 个所选账号更新为「${label}」`);
  } catch (err: unknown) {
    showToast(`批量更新 OAuth 状态失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleBatchDelete() {
  const count = selectedAccountIds.value.size;
  if (count === 0) return;
  if (!confirm(`确定要彻底删除选中的 ${count} 个账号吗？此操作无法撤销！`)) return;

  const remaining = new Set(selectedAccountIds.value);
  try {
    for (const id of selectedAccountIds.value) {
      await api.deleteAccount(id);
      remaining.delete(id);
    }
    showToast(`已批量删除 ${count} 个账号`);
    clearSelection();
  } catch (err: unknown) {
    selectedAccountIds.value = remaining;
    selectionEpoch.value += 1;
    showToast(`批量删除失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    await loadAccounts();
  }
}

async function handleQuickUpdateGroup(accountId: string, newGroup: string) {
  const finalGroup = newGroup === '__UNGROUPED__' ? '' : normalizeGroupName(newGroup);
  try {
    await api.batchSetAccountGroup([accountId], finalGroup);
    const target = accounts.value.find((a) => a.id === accountId);
    const name = target ? target.account_name || target.account_email : '账号';
    showToast(`已更新「${name}」的分组为: ${finalGroup || '未分组'}`);
    await loadAccounts();
  } catch (err: unknown) {
    showToast(`更新分组失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

const shortVaultPath = computed(() => {
  return formatDisplayPath(vaultStatus.vault_path);
});

function getPlatformCount(p: string) {
  if (p === 'ALL') return accounts.value.length;
  return accounts.value.filter((a) => (a.account_type || 'Google').toLowerCase() === p.toLowerCase()).length;
}

const filteredAccounts = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  const list = accounts.value.filter((a) => {
    // 1. 平台过滤
    if (selectedPlatform.value !== 'ALL') {
      if ((a.account_type || 'Google').toLowerCase() !== selectedPlatform.value.toLowerCase()) {
        return false;
      }
    }

    // 2. 状态过滤
    if (selectedStatus.value === 'ACTIVE' && a.deactivated_date) return false;
    if (selectedStatus.value === 'DEACTIVATED' && !a.deactivated_date) return false;

    // 2.5 OAuth 认证状态过滤
    if (selectedOAuthFilter.value === 'UNAUTH' && a.oauth_authorized) return false;
    if (selectedOAuthFilter.value === 'AUTHED' && !a.oauth_authorized) return false;

    // 3. 自定义分组过滤
    if (selectedGroup.value === '__UNGROUPED__') {
      if (a.group && a.group.trim()) return false;
    } else if (selectedGroup.value !== 'ALL') {
      const g = (a.group && a.group.trim()) || '';
      if (g.toLowerCase() !== selectedGroup.value.toLowerCase()) {
        return false;
      }
    }

    // 4. 搜索匹配
    if (!q) return true;
    return (
      a.account_email.toLowerCase().includes(q) ||
      a.account_name.toLowerCase().includes(q) ||
      (a.group && a.group.toLowerCase().includes(q)) ||
      (a.recovery_email && a.recovery_email.toLowerCase().includes(q)) ||
      (a.recovery_phone && a.recovery_phone.toLowerCase().includes(q)) ||
      (a.proxy_node && a.proxy_node.toLowerCase().includes(q)) ||
      (a.notes && a.notes.toLowerCase().includes(q))
    );
  });

  // 5. 排序引擎（默认按分组邻近聚类，组内按名称序号自然排序）
  return sortAccounts(list, selectedSortMode.value);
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
    try {
      const groups = await api.listGroups();
      persistentGroups.value = groups;
    } catch {}

    const pruned = pruneSelectedIds(
      selectedAccountIds.value,
      list.map((a) => a.id)
    );
    if (pruned.size !== selectedAccountIds.value.size) {
      selectedAccountIds.value = pruned;
      selectionEpoch.value += 1;
    }

    if (
      selectedGroup.value === '__UNGROUPED__' &&
      ungroupedCount.value === 0
    ) {
      selectedGroup.value = 'ALL';
    } else if (
      selectedGroup.value !== 'ALL' &&
      selectedGroup.value !== '__UNGROUPED__'
    ) {
      const activeLower = selectedGroup.value.toLowerCase();
      const stillExists = existingGroupNames.value.some(
        (g) => g.toLowerCase() === activeLower
      );
      if (!stillExists) {
        selectedGroup.value = 'ALL';
      }
    }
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
  oauthLaunchBusy.value = true;
  try {
    const res = await api.launchBrowser(account, undefined, url);
    if (!res || !res.ok) {
      const errMsg = res?.error || '未能启动指纹浏览器';
      showToast(`❌ 启动失败: ${errMsg}`);
      api.logFromFrontend('error', `启动 OAuth 浏览器失败: ${errMsg}`, 'App');
      return;
    }
    if (res.warning) {
      showToast(res.warning);
    }

    // 标记账号为已完成 OAuth 认证并自动持久化
    const updated: GoogleAccount = {
      ...account,
      oauth_authorized: true,
      oauth_authorized_at: Date.now(),
    };
    try {
      await api.updateAccount(updated);
      const idx = accounts.value.findIndex((a) => a.id === account.id);
      if (idx !== -1) {
        accounts.value[idx] = updated;
      }
    } catch (saveErr) {
      console.warn('持久化账号 OAuth 状态失败', saveErr);
    }

    showToast(`🚀 已为 [${account.account_email}] 启动独立指纹沙箱，并标记 OAuth 授权状态`);
    showOAuthModal.value = false;
    api.clearPendingOAuth();
    pendingOAuthUrl.value = null;
  } catch (err: unknown) {
    const msg = err instanceof Error ? err.message : String(err);
    showToast(`启动失败: ${msg}`);
    api.logFromFrontend('error', `启动 OAuth 浏览器失败: ${msg}`, 'App');
  } finally {
    oauthLaunchBusy.value = false;
  }
}

async function handleToggleAccountOAuth(account: GoogleAccount) {
  try {
    const nextState = !account.oauth_authorized;
    const updated: GoogleAccount = {
      ...account,
      oauth_authorized: nextState,
      oauth_authorized_at: nextState ? Date.now() : 0,
    };
    await api.updateAccount(updated);
    const idx = accounts.value.findIndex((a) => a.id === account.id);
    if (idx !== -1) {
      accounts.value[idx] = updated;
    }
    const name = account.account_name || account.account_email;
    if (nextState) {
      showToast(`已标记 [${name}] 为「🛡️ 已完成 OAuth 认证」`);
    } else {
      showToast(`已将 [${name}] 恢复为「⚪ 待认证」`);
    }
  } catch (err: unknown) {
    showToast(`更新 OAuth 状态失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleLogout(customNotice?: string | Event) {
  try {
    await clearSensitiveClipboardNow();
    const status = await api.lockVault();
    Object.assign(vaultStatus, status);
    accounts.value = [];
    persistentGroups.value = [];
    selectedAccount.value = null;
    searchQuery.value = '';
    selectedGroup.value = 'ALL';
    showAgyMenu.value = false;
    isSortMenuOpen.value = false;
    showAccountModal.value = false;
    showBatchRenameModal.value = false;
    showGroupManagerModal.value = false;
    showProxyModal.value = false;
    showExportModal.value = false;
    showOAuthModal.value = false;
    clearSelection();
    showToast(typeof customNotice === 'string' && customNotice ? customNotice : '已安全退出到登录页');
  } catch (err: unknown) {
    showToast(`退出失败: ${err instanceof Error ? err.message : String(err)}`);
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
  accountModalBusy.value = true;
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
  } finally {
    accountModalBusy.value = false;
  }
}

async function handleBatchSaved(batch: Partial<GoogleAccount>[]) {
  accountModalBusy.value = true;
  try {
    const count = await api.batchImportAccounts(batch);
    showToast(`成功一键批量导入 ${count} 个账号！`);
    showAccountModal.value = false;
    await loadAccounts();
  } catch (err: unknown) {
    showToast(`批量导入失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    accountModalBusy.value = false;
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
      if (res.warning) {
        showToast(res.warning);
      } else {
        showToast(`🚀 指纹浏览器已启动 (${res.profile_code})`);
      }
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
      if (selectedAccountIds.value.has(id)) {
        const next = new Set(selectedAccountIds.value);
        next.delete(id);
        selectedAccountIds.value = next;
        selectionEpoch.value += 1;
      }
      showToast('账号已从保险箱删除');
      await loadAccounts();
    } catch (err: unknown) {
      showToast(`删除失败: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
}

function isTextEditingElement(el: Element | null): boolean {
  if (!el) return false;
  if ((el as HTMLElement).isContentEditable) return true;
  if (el.tagName === 'TEXTAREA') return true;
  if (el.tagName === 'INPUT') {
    const type = ((el as HTMLInputElement).type || 'text').toLowerCase();
    return !['checkbox', 'radio', 'button', 'submit', 'reset'].includes(type);
  }
  return false;
}

function handleGlobalKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (e.defaultPrevented) return;
    if (showOAuthModal.value || showLogModal.value) return;
    if (showGroupManagerModal.value) {
      e.preventDefault();
      showGroupManagerModal.value = false;
      return;
    }
    if (showBatchRenameModal.value) {
      e.preventDefault();
      showBatchRenameModal.value = false;
      return;
    }
    if (showProxyModal.value) {
      e.preventDefault();
      showProxyModal.value = false;
      return;
    }
    if (showExportModal.value) {
      e.preventDefault();
      showExportModal.value = false;
      return;
    }
    if (showAccountModal.value) {
      e.preventDefault();
      showAccountModal.value = false;
      return;
    }
    if (isSortMenuOpen.value || showAgyMenu.value) {
      isSortMenuOpen.value = false;
      showAgyMenu.value = false;
      return;
    }
    if (
      vaultStatus.is_unlocked &&
      !isTextEditingElement(document.activeElement) &&
      selectedAccountIds.value.size > 0
    ) {
      e.preventDefault();
      clearSelection();
      showToast('已取消批量选择 (Esc)');
    }
    return;
  }

  if ((e.ctrlKey || e.metaKey) && (e.key === 'i' || e.key === 'I')) {
    if (isTextEditingElement(document.activeElement)) return;
    if (!vaultStatus.is_unlocked || isAnyModalOpen.value) return;

    e.preventDefault();
    handleInvertSelection();
    showToast('已反选当前列表账号 (Ctrl+I)');
  }
}

onMounted(() => {
  api.getAppVersionInfo().then((info) => {
    appVersion.value = info;
  }).catch((e) => {
    console.warn('Failed to load version info', e);
  });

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

  window.addEventListener('pointerdown', handleClickOutside, true);
  window.addEventListener('click', handleClickOutside, true);
  window.addEventListener('scroll', handleSortScrollOrResize, true);
  window.addEventListener('resize', handleSortScrollOrResize);
  window.addEventListener('keydown', handleGlobalKeydown);

  window.addEventListener('pointerdown', recordUserActivity, { passive: true });
  window.addEventListener('keydown', recordUserActivity, { passive: true });
  window.addEventListener('scroll', recordUserActivity, { passive: true, capture: true });
  idleAutoLockTimer = window.setInterval(() => {
    if (!vaultStatus.is_unlocked || autoLockMinutes.value <= 0) {
      return;
    }
    const idleMs = autoLockMinutes.value * 60_000;
    if (Date.now() - lastUserActivityAt >= idleMs) {
      lastUserActivityAt = Date.now();
      void handleLogout(`由于 ${autoLockMinutes.value} 分钟未操作，已自动锁定保险箱`);
    }
  }, 15_000);
});

onUnmounted(() => {
  window.removeEventListener('pointerdown', handleClickOutside, true);
  window.removeEventListener('click', handleClickOutside, true);
  window.removeEventListener('scroll', handleSortScrollOrResize, true);
  window.removeEventListener('resize', handleSortScrollOrResize);
  window.removeEventListener('keydown', handleGlobalKeydown);
  window.removeEventListener('pointerdown', recordUserActivity);
  window.removeEventListener('keydown', recordUserActivity);
  window.removeEventListener('scroll', recordUserActivity, true);
  if (countdownTimer !== null) clearInterval(countdownTimer);
  if (toastTimer !== null) clearTimeout(toastTimer);
  if (oauthPollTimer !== null) clearInterval(oauthPollTimer);
  if (agyStatusTimer !== null) clearInterval(agyStatusTimer);
  if (idleAutoLockTimer !== null) clearInterval(idleAutoLockTimer);
});
</script>

<style scoped>
.app-container {
  height: 100vh;
  max-height: 100vh;
  background: var(--bg-main, #0f172a);
  color: var(--text-main, #f8fafc);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.workspace-layout {
  display: flex;
  flex-direction: column;
  height: 100vh;
  max-height: 100vh;
  overflow: hidden;
  flex: 1;
  min-height: 0;
}

/* 顶栏 */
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
.btn-lock:hover {
  border-color: #f43f5e;
  color: #f43f5e;
}

/* 次级工具栏 */
.toolbar-sub {
  background: rgba(15, 23, 42, 0.4);
  border-bottom: 1px solid var(--border-color, #334155);
  padding: 8px 16px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px 14px;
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
  flex-shrink: 0;
  white-space: nowrap;
}
.chip-group {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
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
  white-space: nowrap;
}
.chip-btn.active {
  background: rgba(56, 189, 248, 0.12);
  border-color: rgba(56, 189, 248, 0.35);
  color: #38bdf8;
  font-weight: 600;
}
.chip-oauth.unauth.active {
  background: rgba(248, 250, 252, 0.12);
  border-color: rgba(248, 250, 252, 0.4);
  color: #f8fafc;
}
.chip-oauth.authed.active {
  background: rgba(52, 211, 153, 0.14);
  border-color: rgba(52, 211, 153, 0.45);
  color: #34d399;
}
.chip-count {
  font-size: 0.65rem;
  background: rgba(255, 255, 255, 0.08);
  padding: 0 4px;
  border-radius: 999px;
}

.btn-manage-groups {
  border: 1px dashed #475569 !important;
  color: #38bdf8 !important;
  font-weight: 500;
}
.btn-manage-groups:hover {
  background: rgba(56, 189, 248, 0.15) !important;
  border-color: #38bdf8 !important;
}

/* 底部悬浮批量操作栏 */
.batch-action-bar {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  background: #0f172a;
  border: 1px solid #38bdf8;
  border-radius: 12px;
  padding: 10px 18px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 18px;
  z-index: 1000;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.6), 0 0 15px rgba(56, 189, 248, 0.25);
  min-width: min(580px, calc(100vw - 24px));
  max-width: calc(100vw - 24px);
  box-sizing: border-box;
}

.batch-bar-left {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 10px;
}

.batch-count-tag {
  font-size: 0.85rem;
  color: #e2e8f0;
  white-space: nowrap;
}
.batch-count-tag strong {
  color: #38bdf8;
  font-size: 1rem;
}

.batch-hidden-hint {
  font-size: 0.74rem;
  color: #fbbf24;
  background: rgba(245, 158, 11, 0.14);
  border: 1px solid rgba(245, 158, 11, 0.35);
  border-radius: 999px;
  padding: 1px 7px;
  white-space: nowrap;
}

.btn-batch-link {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 0.78rem;
  cursor: pointer;
  padding: 2px 4px;
  white-space: nowrap;
}
.btn-batch-link:hover {
  color: #38bdf8;
  text-decoration: underline;
}

.batch-bar-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 10px;
}

.batch-group-selector {
  display: flex;
  align-items: center;
  gap: 8px;
}

.batch-selector-label {
  font-size: 0.8rem;
  color: #cbd5e1;
  font-weight: 500;
  white-space: nowrap;
}

.btn-batch-rename {
  background: rgba(56, 189, 248, 0.15);
  border: 1px solid rgba(56, 189, 248, 0.4);
  color: #38bdf8;
  border-radius: 6px;
  padding: 5px 12px;
  font-size: 0.82rem;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  transition: all 0.15s ease;
}
.btn-batch-rename:hover {
  background: rgba(56, 189, 248, 0.28);
  color: #bae6fd;
}

.btn-batch-oauth {
  padding: 5px 12px;
  border-radius: 6px;
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  transition: all 0.15s ease;
}
.btn-batch-oauth.authed {
  background: rgba(16, 185, 129, 0.15);
  border: 1px solid rgba(16, 185, 129, 0.4);
  color: #34d399;
}
.btn-batch-oauth.authed:hover {
  background: rgba(16, 185, 129, 0.25);
}
.btn-batch-oauth.unauth {
  background: rgba(245, 158, 11, 0.15);
  border: 1px solid rgba(245, 158, 11, 0.4);
  color: #fbbf24;
}
.btn-batch-oauth.unauth:hover {
  background: rgba(245, 158, 11, 0.25);
}

.btn-batch-delete {
  background: rgba(244, 63, 94, 0.15);
  border: 1px solid rgba(244, 63, 94, 0.4);
  color: #fb7185;
  border-radius: 6px;
  padding: 5px 12px;
  font-size: 0.82rem;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.15s ease;
}
.btn-batch-delete:hover {
  background: #f43f5e;
  color: #fff;
}

.slide-up-enter-active, .slide-up-leave-active {
  transition: all 0.25s ease-out;
}
.slide-up-enter-from, .slide-up-leave-to {
  opacity: 0;
  transform: translate(-50%, 20px);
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
  min-height: 0;
  overflow-y: auto;
  padding: 16px 20px;
}
.main-content.has-batch-bar {
  padding-bottom: 104px;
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

/* 排序下拉框 */
.sort-filter-group {
  position: relative;
}

.custom-sort-dropdown {
  position: relative;
  display: inline-block;
}

.sort-trigger-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  padding: 4px 10px;
  border-radius: 6px;
  font-size: 0.8rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
}

.sort-trigger-btn:hover,
.sort-trigger-btn.is-open {
  border-color: #38bdf8;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
  box-shadow: 0 0 8px rgba(56, 189, 248, 0.15);
}

.sort-icon {
  font-size: 0.82rem;
}

.sort-caret {
  font-size: 0.68rem;
  opacity: 0.7;
  transition: transform 0.15s ease;
}

.sort-trigger-btn.is-open .sort-caret {
  transform: rotate(180deg);
}

.sort-popover-menu {
  position: fixed;
  z-index: 10050;
  width: 256px;
  display: flex;
  flex-direction: column;
  background: #0f172a;
  border: 1px solid rgba(56, 189, 248, 0.28);
  border-radius: 8px;
  box-shadow: 0 12px 28px rgba(0, 0, 0, 0.75), 0 0 1px rgba(56, 189, 248, 0.4);
  overflow: hidden;
  backdrop-filter: blur(8px);
}

.popover-fade-enter-active,
.popover-fade-leave-active {
  transition: opacity 0.15s ease, transform 0.15s ease;
}
.popover-fade-enter-from,
.popover-fade-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

.sort-popover-header {
  flex-shrink: 0;
  padding: 7px 10px;
  background: rgba(255, 255, 255, 0.03);
  border-bottom: 1px solid rgba(51, 65, 85, 0.6);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 0.72rem;
  font-weight: 600;
  color: #94a3b8;
}

.btn-popover-close {
  background: transparent;
  border: none;
  color: #94a3b8;
  font-size: 0.85rem;
  line-height: 1;
  padding: 2px 5px;
  border-radius: 4px;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: all 0.15s ease;
}

.btn-popover-close:hover {
  background: rgba(255, 255, 255, 0.12);
  color: #f8fafc;
}

.sort-popover-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 5px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.sort-popover-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border-radius: 6px;
  font-size: 0.78rem;
  color: #cbd5e1;
  cursor: pointer;
  transition: all 0.12s ease;
}

.sort-popover-item:hover {
  background: rgba(56, 189, 248, 0.14);
  color: #38bdf8;
}

.sort-popover-item.is-active {
  background: rgba(56, 189, 248, 0.18);
  color: #38bdf8;
  font-weight: 600;
}

.opt-icon {
  font-size: 0.82rem;
  flex-shrink: 0;
}

.opt-label {
  flex: 1;
  white-space: nowrap;
}

.opt-check {
  font-size: 0.82rem;
  font-weight: bold;
  color: #34d399;
  margin-left: 6px;
  flex-shrink: 0;
}

.accounts-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
  gap: 16px;
}
.accounts-grid.grid-full {
  grid-template-columns: repeat(auto-fill, minmax(420px, 1fr));
  gap: 20px;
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
  z-index: 2500;
  pointer-events: none;
  transition: bottom 0.2s ease;
}
.toast.toast-above-batch {
  bottom: 96px;
}
.fade-enter-active, .fade-leave-active { transition: opacity 0.25s, transform 0.25s; }
.fade-enter-from, .fade-leave-to { opacity: 0; transform: translateY(10px); }

/* 等比例自适应响应式适配断点 */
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
