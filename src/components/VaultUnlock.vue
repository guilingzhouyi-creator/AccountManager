<template>
  <div class="unlock-container">
    <div class="unlock-card">
      <div class="brand-header">
        <div class="logo-badge">
          <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <rect x="3" y="11" width="18" height="11" rx="2" ry="2"></rect>
            <path d="M7 11V7a5 5 0 0 1 10 0v4"></path>
          </svg>
        </div>
        <h1>Google 账号管理保险箱</h1>
        <p class="subtitle">单文件本地离线加密存储 · 零网络外联 · 2FA 实时算法</p>
      </div>

      <!-- Agy Studio OAuth 挂起提示条 -->
      <div v-if="hasPendingOAuth" class="oauth-pending-banner">
        <span class="pulse-icon">⚡</span>
        <div>
          <div class="banner-title">检测到 Agy Studio 发起的 OAuth 认证请求</div>
          <div class="banner-desc">请输入主密码解锁保险箱，系统将自动进入账号选择与指纹沙箱授权流程</div>
        </div>
      </div>

      <div class="mode-tabs">
        <button
          :class="['tab-btn', mode === 'unlock' ? 'active' : '']"
          @click="mode = 'unlock'"
        >
          解锁现有文件
        </button>
        <button
          :class="['tab-btn', mode === 'create' ? 'active' : '']"
          @click="mode = 'create'"
        >
          新建加密保险箱
        </button>
      </div>

      <form @submit.prevent="handleSubmit" class="form-body">
        <div class="form-group">
          <label>保险箱文件路径 (.vault)</label>
          <div class="input-with-action">
            <input
              type="text"
              v-model="vaultPath"
              placeholder="例如: C:\Vault\google-accounts.vault 或 accounts.vault"
              required
            />
            <button type="button" class="btn-secondary" @click="useDefaultPath">默认路径</button>
          </div>
        </div>

        <div class="form-group">
          <label>主密码 (Master Password)</label>
          <div class="password-wrapper">
            <input
              :type="showPassword ? 'text' : 'password'"
              v-model="password"
              placeholder="请输入主密码"
              required
            />
            <button type="button" class="toggle-eye" @click="showPassword = !showPassword">
              {{ showPassword ? '隐藏' : '显示' }}
            </button>
          </div>
        </div>

        <div v-if="mode === 'create'" class="form-group">
          <label>确认主密码</label>
          <input
            type="password"
            v-model="confirmPassword"
            placeholder="请再次输入主密码"
            required
          />
        </div>

        <div v-if="errorMessage" class="error-box">
          {{ errorMessage }}
        </div>

        <button type="submit" class="btn-primary submit-btn" :disabled="loading">
          {{ loading ? '处理中...' : (mode === 'unlock' ? '安全解锁保险箱' : '创建并初始化保险箱') }}
        </button>
      </form>

      <div class="security-notice">
        <div class="notice-title">🛡️ 架构安全提示</div>
        <p>本软件采用 <strong>Argon2id</strong> 强抗暴力破解算法派生密钥与 <strong>AES-256-GCM</strong> 认证加密。主密码绝不落盘，一旦遗忘将无法找回数据，请妥善保管。</p>
      </div>

      <div class="unlock-footer-links">
        <button type="button" class="btn-text-link" @click="emit('open-logs')">
          📋 查看系统运行日志 (排障与自检)
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { api } from '../api';

defineProps<{
  hasPendingOAuth?: boolean;
}>();

const emit = defineEmits(['unlocked', 'open-logs']);

const mode = ref('unlock');
const vaultPath = ref('accounts.vault');
const password = ref('');
const confirmPassword = ref('');
const showPassword = ref(false);
const loading = ref(false);
const errorMessage = ref('');

onMounted(async () => {
  const saved = localStorage.getItem('last_vault_path');
  if (saved) {
    vaultPath.value = saved;
  } else {
    try {
      const def = await api.getDefaultVaultPath();
      if (def) vaultPath.value = def;
    } catch {}
  }
});

const useDefaultPath = async () => {
  try {
    const def = await api.getDefaultVaultPath();
    vaultPath.value = def || 'accounts.vault';
  } catch {
    vaultPath.value = 'accounts.vault';
  }
};

const handleSubmit = async () => {
  errorMessage.value = '';
  if (!vaultPath.value.trim()) {
    errorMessage.value = '请输入有效的保险箱文件路径';
    return;
  }
  if (!password.value) {
    errorMessage.value = '请输入主密码';
    return;
  }

  if (mode.value === 'create') {
    if (password.value !== confirmPassword.value) {
      errorMessage.value = '两次输入的主密码不一致';
      return;
    }
    if (password.value.length < 6) {
      errorMessage.value = '主密码建议至少 6 位以上以保障安全';
      return;
    }
  }

  loading.value = true;
  try {
    let status;
    const cleanPath = vaultPath.value.trim();
    if (mode.value === 'unlock') {
      status = await api.unlockVault(cleanPath, password.value);
    } else {
      status = await api.createVault(cleanPath, password.value);
    }
    try {
      localStorage.setItem('last_vault_path', cleanPath);
    } catch {}
    emit('unlocked', status);
  } catch (err) {
    errorMessage.value = String(err);
  } finally {
    loading.value = false;
  }
};
</script>

<style scoped>
.unlock-container {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  padding: 24px;
}

.unlock-card {
  background-color: var(--bg-secondary);
  border: 1px solid var(--border-color);
  border-radius: 16px;
  width: 100%;
  max-width: 480px;
  padding: 36px 32px;
  box-shadow: 0 24px 48px rgba(0, 0, 0, 0.5);
}

.brand-header {
  text-align: center;
  margin-bottom: 24px;
}

.logo-badge {
  display: inline-flex;
  padding: 12px;
  background: rgba(56, 189, 248, 0.1);
  color: var(--accent);
  border-radius: 12px;
  margin-bottom: 12px;
}

.brand-header h1 {
  font-size: 20px;
  font-weight: 700;
  color: var(--text-main);
  margin-bottom: 6px;
}

.subtitle {
  font-size: 13px;
  color: var(--text-muted);
}

.mode-tabs {
  display: flex;
  background-color: var(--bg-input);
  border-radius: 8px;
  padding: 4px;
  margin-bottom: 20px;
}

.tab-btn {
  flex: 1;
  padding: 8px;
  border-radius: 6px;
  font-size: 13px;
  font-weight: 500;
  color: var(--text-muted);
  background: transparent;
}

.tab-btn.active {
  background-color: var(--bg-hover);
  color: var(--text-main);
}

.form-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.form-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.form-group label {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-muted);
}

.input-with-action {
  display: flex;
  gap: 8px;
}

.input-with-action input {
  flex: 1;
}

.password-wrapper {
  position: relative;
  display: flex;
  align-items: center;
}

.password-wrapper input {
  width: 100%;
  padding-right: 56px;
}

.toggle-eye {
  position: absolute;
  right: 8px;
  background: transparent;
  color: var(--text-muted);
  font-size: 12px;
  padding: 4px 8px;
  border-radius: 4px;
}
.toggle-eye:hover {
  color: var(--text-main);
}

.error-box {
  background-color: rgba(239, 68, 68, 0.15);
  border: 1px solid rgba(239, 68, 68, 0.3);
  color: var(--danger);
  padding: 10px 14px;
  border-radius: 8px;
  font-size: 13px;
}

.submit-btn {
  width: 100%;
  padding: 12px;
  font-size: 14px;
  margin-top: 8px;
}

.security-notice {
  margin-top: 24px;
  padding-top: 20px;
  border-top: 1px solid var(--border-color);
  font-size: 12px;
  color: var(--text-muted);
  line-height: 1.5;
}

.notice-title {
  font-weight: 600;
  color: var(--text-main);
  margin-bottom: 4px;
}

.oauth-pending-banner {
  background: rgba(137, 180, 250, 0.12);
  border: 1px solid rgba(137, 180, 250, 0.35);
  border-radius: 10px;
  padding: 12px 14px;
  margin-bottom: 18px;
  display: flex;
  align-items: center;
  gap: 12px;
  text-align: left;
}
.pulse-icon {
  font-size: 24px;
}
.banner-title {
  font-size: 13px;
  font-weight: 600;
  color: #89b4fa;
}
.banner-desc {
  font-size: 11px;
  color: #a6adc8;
  margin-top: 2px;
}
.unlock-footer-links {
  margin-top: 16px;
  text-align: center;
}
.btn-text-link {
  background: transparent;
  border: none;
  color: #89b4fa;
  font-size: 12px;
  cursor: pointer;
  padding: 4px 8px;
  border-radius: 4px;
  transition: all 0.2s;
}
.btn-text-link:hover {
  text-decoration: underline;
  background: rgba(137, 180, 250, 0.1);
}
</style>
