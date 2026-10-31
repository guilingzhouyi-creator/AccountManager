<template>
  <div class="app-container">
    <!-- 未解锁时显示解锁/创建界面 -->
    <VaultUnlock v-if="!vaultStatus.is_unlocked" @unlocked="handleUnlocked" />

    <!-- 解锁后主界面 -->
    <div v-else class="workspace-layout">
      <!-- 顶栏导航 -->
      <header class="top-nav">
        <div class="nav-brand">
          <div class="nav-logo">G</div>
          <div>
            <div class="brand-title">Google 账号保险箱</div>
            <div class="vault-info">
              <span class="status-dot"></span>
              <span class="vault-path mono" :title="vaultStatus.vault_path || ''">
                {{ shortVaultPath }}
              </span>
            </div>
          </div>
        </div>

        <!-- 搜索栏 -->
        <div class="search-bar">
          <span class="search-icon">🔍</span>
          <input
            type="text"
            v-model="searchQuery"
            placeholder="搜索邮箱、账号名、电话、辅助邮箱或备注..."
          />
          <button v-if="searchQuery" class="clear-search" @click="searchQuery = ''">×</button>
        </div>

        <!-- 工具栏按钮 -->
        <div class="nav-actions">
          <button class="btn-primary" @click="openCreateModal">
            + 新增账号
          </button>
          <button class="btn-secondary" @click="showExportModal = true">
            备份 / 导入
          </button>
          <button class="btn-secondary btn-lock" @click="handleLock" title="锁定并清除内存数据">
            🔒 锁定
          </button>
        </div>
      </header>

      <!-- 主体内容区 -->
      <main class="main-content">
        <div class="content-header">
          <div class="accounts-summary">
            已收录 <strong>{{ filteredAccounts.length }}</strong> / {{ accounts.length }} 个 Google 账号
          </div>
        </div>

        <!-- 空数据提示 -->
        <div v-if="filteredAccounts.length === 0" class="empty-state">
          <div class="empty-icon">📂</div>
          <div v-if="accounts.length === 0" class="empty-title">当前保险箱暂无账号数据</div>
          <div v-else class="empty-title">没有找到匹配「{{ searchQuery }}」的账号</div>
          <p class="empty-desc">
            {{ accounts.length === 0 ? '点击右上角「+ 新增账号」开始录入您的第一个 Google 账号' : '请尝试更换搜索关键字' }}
          </p>
          <button v-if="accounts.length === 0" class="btn-primary" @click="openCreateModal">
            立即新增账号
          </button>
        </div>

        <!-- 账号卡片网格 -->
        <div v-else class="accounts-grid">
          <AccountCard
            v-for="acc in filteredAccounts"
            :key="acc.id"
            :account="acc"
            @edit="openEditModal"
            @delete="confirmDelete"
            @toast="showToast"
          />
        </div>
      </main>
    </div>

    <!-- 弹窗组件 -->
    <AccountModal
      v-if="showAccountModal"
      :account="selectedAccount"
      @close="showAccountModal = false"
      @saved="handleAccountSaved"
    />

    <ExportImportModal
      v-if="showExportModal"
      @close="showExportModal = false"
      @toast="showToast"
      @refresh="loadAccounts"
    />

    <!-- Toast 浮动提示 -->
    <div v-if="toastMessage" class="toast">
      {{ toastMessage }}
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, onMounted } from 'vue';
import type { GoogleAccount, VaultStatus } from './types';
import { api } from './api';
import VaultUnlock from './components/VaultUnlock.vue';
import AccountCard from './components/AccountCard.vue';
import AccountModal from './components/AccountModal.vue';
import ExportImportModal from './components/ExportImportModal.vue';

const vaultStatus = reactive<VaultStatus>({
  is_unlocked: false,
  vault_path: null,
  account_count: 0,
});

const accounts = ref<GoogleAccount[]>([]);
const searchQuery = ref('');

const showAccountModal = ref(false);
const showExportModal = ref(false);
const selectedAccount = ref<GoogleAccount | null>(null);

const toastMessage = ref('');
let toastTimer: any = null;

const shortVaultPath = computed(() => {
  if (!vaultStatus.vault_path) return '未加载';
  const parts = vaultStatus.vault_path.split(/[\\/]/);
  return parts.length > 2 ? `.../${parts.slice(-2).join('/')}` : vaultStatus.vault_path;
});

const filteredAccounts = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  if (!q) return accounts.value;
  return accounts.value.filter((a) => {
    return (
      a.account_email.toLowerCase().includes(q) ||
      a.account_name.toLowerCase().includes(q) ||
      (a.recovery_email && a.recovery_email.toLowerCase().includes(q)) ||
      (a.recovery_phone && a.recovery_phone.toLowerCase().includes(q)) ||
      (a.notes && a.notes.toLowerCase().includes(q))
    );
  });
});

const showToast = (msg: string) => {
  toastMessage.value = msg;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastMessage.value = '';
  }, 2500);
};

const checkStatus = async () => {
  try {
    const status = await api.getVaultStatus();
    Object.assign(vaultStatus, status);
    if (status.is_unlocked) {
      await loadAccounts();
    }
  } catch (err) {
    console.error('获取保险箱状态失败', err);
  }
};

const handleUnlocked = (status: VaultStatus) => {
  Object.assign(vaultStatus, status);
  loadAccounts();
  showToast('保险箱已成功解锁');
};

const loadAccounts = async () => {
  try {
    accounts.value = await api.listAccounts();
    vaultStatus.account_count = accounts.value.length;
  } catch (err) {
    showToast(`加载账号列表失败: ${err}`);
  }
};

const handleLock = async () => {
  try {
    await api.lockVault();
    vaultStatus.is_unlocked = false;
    vaultStatus.vault_path = null;
    vaultStatus.account_count = 0;
    accounts.value = [];
    showToast('保险箱已安全锁定');
  } catch (err) {
    showToast(`锁定失败: ${err}`);
  }
};

const openCreateModal = () => {
  selectedAccount.value = null;
  showAccountModal.value = true;
};

const openEditModal = (acc: GoogleAccount) => {
  selectedAccount.value = acc;
  showAccountModal.value = true;
};

const handleAccountSaved = () => {
  loadAccounts();
  showToast('账号信息已安全加密落盘');
};

const confirmDelete = async (id: string) => {
  if (confirm('确定要删除此 Google 账号吗？删除后不可恢复。')) {
    try {
      await api.deleteAccount(id);
      loadAccounts();
      showToast('账号已从保险箱移除');
    } catch (err) {
      showToast(`删除失败: ${err}`);
    }
  }
};

onMounted(() => {
  checkStatus();
});
</script>

<style scoped>
.app-container {
  min-height: 100vh;
  background-color: var(--bg-primary);
}

.workspace-layout {
  display: flex;
  flex-direction: column;
  min-height: 100vh;
}

.top-nav {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 24px;
  background-color: var(--bg-secondary);
  border-bottom: 1px solid var(--border-color);
  gap: 20px;
}

.nav-brand {
  display: flex;
  align-items: center;
  gap: 12px;
}

.nav-logo {
  width: 34px;
  height: 34px;
  border-radius: 8px;
  background: linear-gradient(135deg, #4285f4, #ea4335, #fbbc05, #34a853);
  display: flex;
  align-items: center;
  justify-content: center;
  color: #fff;
  font-weight: 700;
  font-size: 16px;
}

.brand-title {
  font-size: 15px;
  font-weight: 700;
  color: var(--text-main);
}

.vault-info {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text-muted);
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background-color: var(--success);
  box-shadow: 0 0 8px rgba(16, 185, 129, 0.6);
}

.vault-path {
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.search-bar {
  flex: 1;
  max-width: 520px;
  position: relative;
  display: flex;
  align-items: center;
}

.search-icon {
  position: absolute;
  left: 12px;
  font-size: 13px;
  color: var(--text-muted);
  pointer-events: none;
}

.search-bar input {
  width: 100%;
  padding-left: 36px;
  padding-right: 32px;
  background-color: var(--bg-input);
  font-size: 13px;
}

.clear-search {
  position: absolute;
  right: 10px;
  background: transparent;
  color: var(--text-muted);
  font-size: 16px;
}

.nav-actions {
  display: flex;
  align-items: center;
  gap: 10px;
}

.btn-lock {
  color: var(--warning);
}

.main-content {
  flex: 1;
  padding: 24px 32px;
  max-width: 1400px;
  width: 100%;
  margin: 0 auto;
}

.content-header {
  margin-bottom: 20px;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.accounts-summary {
  font-size: 14px;
  color: var(--text-muted);
}

.accounts-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(380px, 1fr));
  gap: 20px;
}

.empty-state {
  text-align: center;
  padding: 60px 20px;
  background-color: rgba(30, 41, 59, 0.4);
  border: 1px dashed var(--border-color);
  border-radius: 16px;
  max-width: 500px;
  margin: 40px auto;
}

.empty-icon {
  font-size: 48px;
  margin-bottom: 12px;
}

.empty-title {
  font-size: 16px;
  font-weight: 600;
  margin-bottom: 6px;
}

.empty-desc {
  font-size: 13px;
  color: var(--text-muted);
  margin-bottom: 20px;
}
</style>
