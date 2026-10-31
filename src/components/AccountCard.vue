<template>
  <div class="account-card">
    <div class="card-header">
      <div class="account-title-group">
        <div class="google-avatar">G</div>
        <div>
          <div class="account-name">{{ account.account_name }}</div>
          <div class="account-email" @click="copyText(account.account_email, '账号邮箱')">
            {{ account.account_email }}
            <span class="copy-hint">复制</span>
          </div>
        </div>
      </div>
      <div class="card-actions">
        <button class="btn-icon" title="编辑账号" @click="$emit('edit', account)">
          ✏️
        </button>
        <button class="btn-icon danger" title="删除账号" @click="$emit('delete', account.id)">
          🗑️
        </button>
      </div>
    </div>

    <div class="card-body">
      <!-- 密码行 -->
      <div class="info-row">
        <span class="info-label">密码:</span>
        <div class="info-value mono">
          <span v-if="showPassword">{{ account.password }}</span>
          <span v-else class="password-mask">••••••••••••</span>
        </div>
        <button class="action-link" @click="showPassword = !showPassword">
          {{ showPassword ? '隐藏' : '显示' }}
        </button>
        <button class="action-link" @click="copyText(account.password, '账号密码')">
          复制
        </button>
      </div>

      <!-- 辅助邮箱与电话 -->
      <div class="info-grid">
        <div class="info-cell">
          <span class="info-label">辅助邮箱:</span>
          <span
            v-if="account.recovery_email"
            class="cell-text clickable"
            @click="copyText(account.recovery_email, '辅助邮箱')"
            title="点击复制"
          >
            {{ account.recovery_email }}
          </span>
          <span v-else class="text-empty">未设置</span>
        </div>

        <div class="info-cell">
          <span class="info-label">辅助电话:</span>
          <span
            v-if="account.recovery_phone"
            class="cell-text clickable mono"
            @click="copyText(account.recovery_phone, '辅助电话')"
            title="点击复制"
          >
            {{ account.recovery_phone }}
          </span>
          <span v-else class="text-empty">未设置</span>
        </div>
      </div>

      <!-- 2FA 动态验证码模块 -->
      <div class="totp-container">
        <div v-if="account.two_factor_secret" class="totp-active-panel">
          <div class="totp-meta">
            <span class="totp-badge">2FA 动态口令</span>
            <div class="countdown-indicator" :class="{ warning: remainingSeconds <= 5 }">
              <svg class="progress-ring" width="20" height="20">
                <circle
                  class="progress-ring-bg"
                  stroke="rgba(255, 255, 255, 0.15)"
                  stroke-width="2.5"
                  fill="transparent"
                  r="7.5"
                  cx="10"
                  cy="10"
                />
                <circle
                  class="progress-ring-circle"
                  :stroke="remainingSeconds <= 5 ? 'var(--danger)' : 'var(--accent)'"
                  stroke-width="2.5"
                  :stroke-dasharray="strokeDasharray"
                  :stroke-dashoffset="strokeDashoffset"
                  fill="transparent"
                  r="7.5"
                  cx="10"
                  cy="10"
                />
              </svg>
              <span>{{ remainingSeconds }}s</span>
            </div>
          </div>

          <div class="totp-code-display" @click="copyText(totpCode, '2FA 动态码')">
            <span class="totp-digit-part mono">{{ formattedCode }}</span>
            <span class="totp-copy-btn">点击复制</span>
          </div>
        </div>
        <div v-else class="totp-empty-panel">
          <span class="text-empty">未配置 2FA Secret（可编辑添加）</span>
        </div>
      </div>

      <!-- 备注说明 -->
      <div v-if="account.notes" class="notes-box">
        <span class="notes-label">备注:</span>
        <span class="notes-content">{{ account.notes }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import type { GoogleAccount } from '../types';
import { api } from '../api';

const props = defineProps<{
  account: GoogleAccount;
}>();

const emit = defineEmits(['edit', 'delete', 'toast']);

const showPassword = ref(false);
const totpCode = ref('------');
const remainingSeconds = ref(30);
let timer: any = null;

const formattedCode = computed(() => {
  if (totpCode.value.length === 6) {
    return `${totpCode.value.slice(0, 3)} ${totpCode.value.slice(3)}`;
  }
  return totpCode.value;
});

const circumference = 2 * Math.PI * 7.5;
const strokeDasharray = `${circumference} ${circumference}`;
const strokeDashoffset = computed(() => {
  const fraction = remainingSeconds.value / 30;
  return circumference - fraction * circumference;
});

const refreshTotp = async () => {
  if (!props.account.two_factor_secret) return;
  try {
    const res = await api.getTotp(props.account.two_factor_secret);
    totpCode.value = res.code;
    remainingSeconds.value = res.remaining_seconds;
  } catch (err) {
    totpCode.value = 'ERROR';
  }
};

const tick = () => {
  if (remainingSeconds.value > 1) {
    remainingSeconds.value -= 1;
  } else {
    refreshTotp();
  }
};

onMounted(() => {
  refreshTotp();
  timer = setInterval(tick, 1000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});

watch(
  () => props.account.two_factor_secret,
  () => {
    refreshTotp();
  }
);

const copyText = async (text: string, label: string) => {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    emit('toast', `已复制 ${label} 到剪贴板`);
  } catch {
    emit('toast', `复制失败，请手动选择复制`);
  }
};
</script>

<style scoped>
.account-card {
  background-color: var(--bg-card);
  border: 1px solid var(--border-color);
  border-radius: 12px;
  padding: 18px 20px;
  transition: transform 0.15s ease, border-color 0.15s ease, box-shadow 0.15s ease;
}

.account-card:hover {
  border-color: rgba(56, 189, 248, 0.4);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.3);
}

.card-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 14px;
  padding-bottom: 12px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}

.account-title-group {
  display: flex;
  align-items: center;
  gap: 12px;
}

.google-avatar {
  width: 38px;
  height: 38px;
  border-radius: 8px;
  background: linear-gradient(135deg, #4285f4, #ea4335, #fbbc05, #34a853);
  display: flex;
  align-items: center;
  justify-content: center;
  color: white;
  font-weight: 700;
  font-size: 18px;
}

.account-name {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-main);
}

.account-email {
  font-size: 13px;
  color: var(--accent);
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 6px;
}
.account-email:hover .copy-hint {
  opacity: 1;
}

.copy-hint {
  font-size: 11px;
  color: var(--text-muted);
  opacity: 0;
  transition: opacity 0.15s;
}

.card-actions {
  display: flex;
  gap: 6px;
}

.btn-icon {
  background: transparent;
  color: var(--text-muted);
  padding: 6px 8px;
  border-radius: 6px;
  font-size: 14px;
}
.btn-icon:hover {
  background-color: var(--bg-hover);
  color: var(--text-main);
}
.btn-icon.danger:hover {
  background-color: rgba(239, 68, 68, 0.2);
  color: var(--danger);
}

.card-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.info-row {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 13px;
}

.info-label {
  color: var(--text-muted);
  font-size: 12px;
  min-width: 60px;
}

.info-value {
  color: var(--text-main);
}

.password-mask {
  letter-spacing: 2px;
  color: var(--text-muted);
}

.action-link {
  background: transparent;
  color: var(--accent);
  font-size: 12px;
  padding: 2px 6px;
  border-radius: 4px;
}
.action-link:hover {
  background: rgba(56, 189, 248, 0.1);
}

.info-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  background-color: rgba(0, 0, 0, 0.2);
  padding: 10px 14px;
  border-radius: 8px;
}

.info-cell {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.cell-text {
  font-size: 13px;
  color: var(--text-main);
}
.cell-text.clickable {
  cursor: pointer;
}
.cell-text.clickable:hover {
  color: var(--accent);
}

.text-empty {
  font-size: 12px;
  color: var(--text-muted);
  font-style: italic;
}

/* 2FA 模块 */
.totp-container {
  margin-top: 4px;
}

.totp-active-panel {
  background: linear-gradient(135deg, rgba(56, 189, 248, 0.08), rgba(30, 41, 59, 0.4));
  border: 1px solid rgba(56, 189, 248, 0.25);
  border-radius: 8px;
  padding: 12px 16px;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.totp-meta {
  display: flex;
  align-items: center;
  gap: 12px;
}

.totp-badge {
  font-size: 11px;
  font-weight: 600;
  background-color: rgba(56, 189, 248, 0.15);
  color: var(--accent);
  padding: 3px 8px;
  border-radius: 4px;
}

.countdown-indicator {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--accent);
  font-weight: 600;
}
.countdown-indicator.warning {
  color: var(--danger);
}

.progress-ring {
  transform: rotate(-90deg);
}

.progress-ring-circle {
  transition: stroke-dashoffset 0.35s;
  stroke-linecap: round;
}

.totp-code-display {
  display: flex;
  align-items: center;
  gap: 10px;
  cursor: pointer;
  padding: 4px 10px;
  border-radius: 6px;
  transition: background-color 0.15s;
}
.totp-code-display:hover {
  background-color: rgba(56, 189, 248, 0.15);
}

.totp-digit-part {
  font-size: 20px;
  font-weight: 700;
  letter-spacing: 2px;
  color: #fff;
}

.totp-copy-btn {
  font-size: 12px;
  color: var(--accent);
  font-weight: 500;
}

.totp-empty-panel {
  background-color: rgba(0, 0, 0, 0.15);
  border-radius: 8px;
  padding: 8px 12px;
  text-align: center;
}

.notes-box {
  background-color: rgba(0, 0, 0, 0.25);
  padding: 8px 12px;
  border-radius: 6px;
  font-size: 12px;
  display: flex;
  gap: 8px;
}

.notes-label {
  color: var(--text-muted);
  flex-shrink: 0;
}

.notes-content {
  color: var(--text-main);
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
