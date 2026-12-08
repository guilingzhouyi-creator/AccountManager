<template>
  <div class="account-card" :class="[mode, 'generic', { 'is-selected': selected }]">
    <!-- 顶部状态栏与操作 -->
    <div class="card-header">
      <div class="account-title-group">
        <input
          type="checkbox"
          class="card-select-check"
          :checked="selected"
          @change="$emit('toggle-select', account.id)"
          title="选择此账号进行批量操作"
        />
        <div class="type-avatar generic">
          {{ (account.account_name || account.account_email || 'A').charAt(0).toUpperCase() }}
        </div>
        <div class="title-details">
          <div class="name-row">
            <span class="account-name">{{ account.account_name || '未命名账号' }}</span>
            <AccountGroupSelect
              :current-group="account.group"
              :existing-groups="existingGroups"
              @change="$emit('quick-update-group', account.id, $event)"
              @open-manager="$emit('open-group-manager')"
            />
          </div>
          <div class="account-email" @click="copyText(account.account_email, '账号')">
            <span class="email-text mono">{{ displayEmail }}</span>
            <button
              type="button"
              class="mini-btn-link"
              @click.stop="revealEmail = !revealEmail"
              title="切换明文/脱敏"
            >
              {{ revealEmail ? '脱敏' : '明文' }}
            </button>
            <span class="copy-pill">复制</span>
          </div>
        </div>
      </div>

      <div class="card-actions">
        <!-- 启动独立浏览器 -->
        <button
          class="btn-launch"
          :disabled="launching"
          @click="handleLaunchBrowser"
          title="启动具有独立指纹和自动登录的隔离浏览器"
        >
          <span v-if="launching">启动中...</span>
          <span v-else>{{ mode === 'compact' ? '🚀 启动' : '🚀 启动浏览器' }}</span>
        </button>

        <!-- 编辑与删除 -->
        <button class="btn-icon" title="编辑账号" @click="$emit('edit', account)">
          ✏️
        </button>
        <button class="btn-icon danger" title="删除账号" @click="$emit('delete', account.id)">
          🗑️
        </button>
      </div>
    </div>

    <!-- 紧凑/完整模式共享的核心凭据区 -->
    <div class="card-body">
      <!-- 状态与使用天数胶囊 -->
      <div class="status-duration-row">
        <span class="usage-pill" :class="usageInfo.color">
          ● {{ usageInfo.status_label }}
        </span>

        <!-- OAuth 认证状态指示与切换胶囊 -->
        <button
          type="button"
          class="oauth-status-pill"
          :class="{ 'is-authed': account.oauth_authorized }"
          @click.stop="$emit('toggle-oauth', account)"
          :title="account.oauth_authorized ? '已完成 Agy OAuth 认证 (点击切换状态)' : '尚未完成 Agy OAuth 认证 (点击标记已完成)'"
        >
          <span v-if="account.oauth_authorized">🛡️ OAuth 已认证</span>
          <span v-else>⚪ 待认证</span>
        </button>

        <!-- 代理节点绑定胶囊 -->
        <button
          type="button"
          class="proxy-pill"
          :class="{ locked: account.node_locked, unconfigured: !account.proxy_node }"
          @click="$emit('open-proxy', account)"
          title="点击配置或切换代理节点"
        >
          <span v-if="account.proxy_node">
            {{ account.node_locked ? '🔒' : '🌐' }} {{ account.proxy_node }}
          </span>
          <span v-else>🌐 配置代理节点</span>
        </button>

        <span v-if="account.password_modified" class="badge-flag green">密码已改</span>
        <span v-if="account.twofa_modified" class="badge-flag green">2FA已改</span>
      </div>

      <!-- 密码行 -->
      <div class="info-row">
        <span class="info-label">密码:</span>
        <div class="info-value mono">
          <span v-if="showPassword">{{ account.password }}</span>
          <span v-else class="password-mask">{{ maskedPassword }}</span>
        </div>
        <button class="action-link" @click="showPassword = !showPassword">
          {{ showPassword ? '隐藏' : '显示' }}
        </button>
        <button class="action-link" @click="copyText(account.password, '密码')">
          复制
        </button>
      </div>

      <!-- 2FA 动态口令区域 -->
      <div class="totp-container">
        <div v-if="account.two_factor_secret" class="totp-active-panel">
          <div class="totp-meta">
            <span class="totp-badge">2FA 实时验证码</span>
            <div class="countdown-indicator" :class="{ warning: remainingSeconds <= 5 }">
              <svg class="progress-ring" width="18" height="18">
                <circle
                  class="progress-ring-bg"
                  stroke="rgba(255, 255, 255, 0.15)"
                  stroke-width="2.5"
                  fill="transparent"
                  r="6.5"
                  cx="9"
                  cy="9"
                />
                <circle
                  class="progress-ring-circle"
                  :stroke="remainingSeconds <= 5 ? 'var(--danger, #f43f5e)' : 'var(--accent, #38bdf8)'"
                  stroke-width="2.5"
                  :stroke-dasharray="strokeDasharray"
                  :stroke-dashoffset="strokeDashoffset"
                  fill="transparent"
                  r="6.5"
                  cx="9"
                  cy="9"
                />
              </svg>
              <span>{{ remainingSeconds }}s</span>
            </div>
          </div>

          <div class="totp-code-row">
            <div
              class="totp-display clickable mono"
              @click="copyText(currentTotpCode, '2FA 验证码')"
              title="点击一键复制"
            >
              <span class="totp-code">{{ formattedTotpCode }}</span>
              <span class="totp-copy-btn">复制</span>
            </div>
          </div>
        </div>

        <div v-else class="totp-empty-panel">
          <span>未设置 2FA 密钥</span>
        </div>
      </div>

      <!-- 完整模式下额外展示的元数据 (辅助邮箱、电话、原2FA、购买时间、备注) -->
      <div v-if="mode === 'full'" class="full-details-section">
        <div class="info-grid">
          <div class="info-cell">
            <span class="info-label">辅助邮箱:</span>
            <span
              v-if="account.recovery_email"
              class="cell-text clickable mono"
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

        <div v-if="account.initial_two_factor_secret && account.initial_two_factor_secret !== account.two_factor_secret" class="info-row initial-2fa">
          <span class="info-label">初始原2FA:</span>
          <span class="info-value mono text-muted">{{ account.initial_two_factor_secret }}</span>
          <button class="action-link" @click="copyText(account.initial_two_factor_secret, '初始2FA')">复制</button>
        </div>

        <div class="dates-row">
          <span v-if="account.purchase_date">购买: {{ account.purchase_date }}</span>
          <span v-if="account.deactivated_date" class="text-danger">停用: {{ account.deactivated_date }}</span>
          <span v-if="account.reg_year">注册年: {{ account.reg_year }}</span>
          <span v-if="account.reg_region">地区: {{ account.reg_region }}</span>
        </div>

        <div v-if="account.notes" class="notes-box">
          <div class="notes-header">📝 备注说明:</div>
          <div class="notes-content">{{ account.notes }}</div>
        </div>
      </div>
    </div>

    <!-- 复制成功反馈浮层 -->
    <transition name="fade">
      <div v-if="toastMessage" class="toast-bubble">
        {{ toastMessage }}
      </div>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import type { AccountEntity, ViewMode } from '../types';
import { api } from '../api';
import { maskEmail, maskPassword } from '../utils/mask';
import { computeUsageInfo } from '../utils/parser';
import { copyToClipboard, copySensitiveToClipboard } from '../utils/clipboard';
import AccountGroupSelect from './AccountGroupSelect.vue';

const props = withDefaults(
  defineProps<{
    account: AccountEntity;
    mode?: ViewMode;
    selected?: boolean;
    existingGroups?: string[];
    countdown?: number;
  }>(),
  {
    mode: 'compact',
    selected: false,
    countdown: 30,
  }
);

const emit = defineEmits<{
  (e: 'edit', account: AccountEntity): void;
  (e: 'delete', id: string): void;
  (e: 'open-proxy', account: AccountEntity): void;
  (e: 'filter-group', group: string): void;
  (e: 'toggle-select', id: string): void;
  (e: 'toggle-oauth', account: AccountEntity): void;
  (e: 'quick-update-group', accountId: string, newGroup: string): void;
  (e: 'open-group-manager'): void;
  (e: 'proxy-rebound', accountId: string, proxyUrl: string, proxyNode: string): void;
}>();

const showPassword = ref(false);
const revealEmail = ref(false);
const launching = ref(false);

const currentTotpCode = ref('------');
const remainingSeconds = ref(props.countdown ?? 30);
const toastMessage = ref('');
let toastTimer: number | null = null;

const displayEmail = computed(() => {
  if (revealEmail.value) return props.account.account_email;
  return maskEmail(props.account.account_email);
});

const maskedPassword = computed(() => {
  return maskPassword(props.account.password);
});

const usageInfo = computed(() => {
  return computeUsageInfo(props.account.purchase_date, props.account.deactivated_date);
});

const formattedTotpCode = computed(() => {
  const code = currentTotpCode.value;
  if (code.length === 6) {
    return `${code.slice(0, 3)} ${code.slice(3)}`;
  }
  return code;
});

const circleRadius = 6.5;
const circleCircumference = 2 * Math.PI * circleRadius;
const strokeDasharray = `${circleCircumference} ${circleCircumference}`;
const strokeDashoffset = computed(() => {
  const progress = (30 - remainingSeconds.value) / 30;
  return circleCircumference * progress;
});

async function refreshTotp() {
  const secret = props.account.two_factor_secret;
  if (!secret) return;
  try {
    const res = await api.getTotp(secret);
    if (props.account.two_factor_secret !== secret) return;
    currentTotpCode.value = res.code;
    remainingSeconds.value = res.remaining_seconds;
  } catch (e) {
    console.warn('TOTP calculation failed', e);
  }
}

// 监听中央统一定时器，彻底消除每张卡片的并发独立计时器与 IPC 争用
watch(() => props.countdown, (val) => {
  if (val !== undefined) {
    remainingSeconds.value = val;
    if (val === 30 || currentTotpCode.value === '------') {
      if (props.account.two_factor_secret) {
        refreshTotp();
      }
    }
  }
});

watch(() => props.account.two_factor_secret, () => {
  if (props.account.two_factor_secret) {
    refreshTotp();
  } else {
    currentTotpCode.value = '------';
  }
});

onMounted(() => {
  if (props.account.two_factor_secret) {
    refreshTotp();
  }
});

async function handleLaunchBrowser() {
  launching.value = true;
  try {
    const res = await api.launchBrowser(props.account);
    if (res.ok) {
      if (res.proxy_rebound) {
        emit(
          'proxy-rebound',
          props.account.id,
          res.effective_proxy_url || '',
          res.effective_proxy_node || ''
        );
      }
      if (res.warning) {
        showToast(res.warning);
      } else {
        showToast(`🚀 指纹浏览器已启动 (${res.profile_code})`);
      }
    } else {
      showToast(`❌ 启动失败: ${res.error || '未知错误'}`);
    }
  } catch (e: unknown) {
    showToast(`❌ 启动失败: ${e instanceof Error ? e.message : String(e)}`);
  } finally {
    launching.value = false;
  }
}

async function copyText(text: string, label: string) {
  if (!text) return;
  const isSensitive = label === '密码' || label.includes('2FA') || label.includes('密钥');
  const ok = isSensitive
    ? await copySensitiveToClipboard(text)
    : await copyToClipboard(text);
  if (!ok) {
    showToast('复制失败');
    return;
  }
  showToast(isSensitive ? `已复制 ${label}（30s后自动清空）` : `已复制 ${label}`);
}

function showToast(msg: string) {
  toastMessage.value = msg;
  if (toastTimer !== null) clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    if (toastMessage.value === msg) {
      toastMessage.value = '';
    }
    toastTimer = null;
  }, 1800);
}

onUnmounted(() => {
  if (toastTimer !== null) clearTimeout(toastTimer);
});
</script>

<style scoped>
.account-card {
  position: relative;
  background: var(--bg-card, #1e293b);
  border: 1px solid var(--border-color, #334155);
  border-radius: 12px;
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
  transition: transform 0.2s, box-shadow 0.2s, border-color 0.2s;
}

.account-card:hover {
  transform: translateY(-2px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  border-color: rgba(56, 189, 248, 0.4);
}

.account-card.chatgpt {
  border-left: 3px solid #10b981;
}
.account-card.google {
  border-left: 3px solid #3b82f6;
}

.account-card.is-selected {
  border-color: #38bdf8 !important;
  background: rgba(14, 165, 233, 0.08) !important;
  box-shadow: 0 0 0 1px #38bdf8, 0 4px 16px rgba(0, 0, 0, 0.35) !important;
}

/* 紧凑模式专用优雅间距与结构优化（解决拥挤变形问题） */
.account-card.compact {
  padding: 12px 14px;
  gap: 8px;
  border-radius: 10px;
}

.account-card.compact .card-header {
  gap: 8px;
}

.account-card.compact .type-avatar {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  font-size: 0.95rem;
}

.account-card.compact .account-title-group {
  gap: 8px;
  min-width: 0;
  flex: 1;
}

.account-card.compact .name-row {
  gap: 5px;
}

.account-card.compact .account-name {
  font-size: 0.88rem;
  max-width: 120px;
}

.account-card.compact .account-email {
  font-size: 0.76rem;
  gap: 4px;
}

.account-card.compact .card-actions {
  gap: 4px;
}

.account-card.compact .btn-launch {
  padding: 4px 8px;
  font-size: 0.72rem;
  font-weight: 600;
  white-space: nowrap;
}

.account-card.compact .btn-icon {
  padding: 3px 6px;
  font-size: 0.78rem;
}

.account-card.compact .status-duration-row {
  margin-bottom: 4px;
  gap: 5px;
}

.account-card.compact .usage-pill,
.account-card.compact .oauth-status-pill,
.account-card.compact .proxy-pill {
  font-size: 0.69rem;
  padding: 1px 6px;
}

.account-card.compact .info-row {
  padding: 2px 0;
  font-size: 0.78rem;
  gap: 6px;
}

.account-card.compact .totp-container {
  padding: 4px 8px;
  margin-top: 2px;
}

.account-card.compact .totp-code {
  font-size: 0.88rem;
  letter-spacing: 0.5px;
}

.account-card.compact .totp-empty-panel {
  padding: 2px 0;
  font-size: 0.72rem;
}

.card-select-check {
  cursor: pointer;
  width: 16px;
  height: 16px;
  accent-color: #0284c7;
  flex-shrink: 0;
}

.card-group-pill-wrap {
  display: inline-flex;
  align-items: center;
  gap: 3px;
}

.card-group-select {
  background: rgba(147, 51, 234, 0.2);
  border: 1px solid rgba(168, 85, 247, 0.35);
  color: #c084fc;
  font-size: 0.7rem;
  padding: 1px 3px;
  border-radius: 4px;
  cursor: pointer;
  outline: none;
}
.card-group-select:hover {
  background: rgba(147, 51, 234, 0.35);
  color: #fff;
}

.card-add-group-select {
  background: rgba(255, 255, 255, 0.05);
  border: 1px dashed #475569;
  color: #94a3b8;
  font-size: 0.7rem;
  padding: 1px 5px;
  border-radius: 4px;
  cursor: pointer;
  outline: none;
  transition: all 0.15s ease;
}
.card-add-group-select:hover {
  border-color: #38bdf8;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.1);
}

/* 顶部信息 */
.card-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.account-title-group {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.type-avatar {
  width: 38px;
  height: 38px;
  border-radius: 10px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-weight: 800;
  font-size: 1.1rem;
  color: #fff;
  flex-shrink: 0;
}
.type-avatar.google {
  background: linear-gradient(135deg, #4285f4, #1a73e8);
}
.type-avatar.chatgpt {
  background: linear-gradient(135deg, #10a37f, #059669);
}
.type-avatar.other {
  background: linear-gradient(135deg, #64748b, #475569);
}

.title-details {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.name-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.account-name {
  font-weight: 700;
  font-size: 0.95rem;
  color: var(--text-main, #f8fafc);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.type-badge {
  font-size: 0.68rem;
  padding: 1px 6px;
  border-radius: 4px;
  font-weight: 600;
}
.type-badge.google { background: rgba(59, 130, 246, 0.2); color: #60a5fa; }
.type-badge.chatgpt { background: rgba(16, 185, 129, 0.2); color: #34d399; }
.type-badge.other { background: rgba(148, 163, 184, 0.2); color: #cbd5e1; }

.account-email {
  display: flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
  font-size: 0.8rem;
  color: #94a3b8;
}
.account-email:hover .email-text { color: #38bdf8; }

.mini-btn-link {
  background: none;
  border: none;
  color: #64748b;
  font-size: 0.7rem;
  cursor: pointer;
  padding: 0 4px;
}
.mini-btn-link:hover { color: #38bdf8; }

.copy-pill {
  font-size: 0.65rem;
  background: rgba(255, 255, 255, 0.08);
  padding: 1px 4px;
  border-radius: 3px;
  opacity: 0;
  transition: opacity 0.2s;
}
.account-email:hover .copy-pill { opacity: 1; }

/* 右侧操作按钮 */
.card-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.btn-launch {
  background: #0284c7;
  color: #fff;
  border: none;
  border-radius: 6px;
  padding: 5px 9px;
  font-size: 0.75rem;
  font-weight: 700;
  cursor: pointer;
  transition: background 0.2s;
}
.btn-launch:hover:not(:disabled) { background: #0369a1; }
.btn-launch:disabled { opacity: 0.5; cursor: not-allowed; }

.btn-icon {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-color, #334155);
  border-radius: 6px;
  padding: 4px 6px;
  cursor: pointer;
  font-size: 0.82rem;
}
.btn-icon:hover { background: rgba(255, 255, 255, 0.12); }
.btn-icon.danger:hover { background: rgba(244, 63, 94, 0.2); border-color: #f43f5e; }

/* 状态与使用天数行 */
.status-duration-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 8px;
}

.usage-pill {
  font-size: 0.72rem;
  padding: 2px 7px;
  border-radius: 999px;
  font-weight: 600;
}
.usage-pill.green { background: rgba(16, 185, 129, 0.15); color: #34d399; }
.usage-pill.gray { background: rgba(148, 163, 184, 0.15); color: #94a3b8; }
.usage-pill.red { background: rgba(244, 63, 94, 0.15); color: #fb7185; }

.oauth-status-pill {
  background: rgba(245, 158, 11, 0.12);
  color: #fbbf24;
  border: 1px solid rgba(245, 158, 11, 0.35);
  border-radius: 999px;
  padding: 2px 8px;
  font-size: 0.72rem;
  font-weight: 500;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 4px;
  transition: all 0.15s ease;
}
.oauth-status-pill:hover {
  filter: brightness(1.2);
  border-color: #fbbf24;
}
.oauth-status-pill.is-authed {
  background: rgba(16, 185, 129, 0.14);
  color: #34d399;
  border-color: rgba(16, 185, 129, 0.4);
  font-weight: 600;
}
.oauth-status-pill.is-authed:hover {
  border-color: #34d399;
}

.proxy-pill {
  background: rgba(56, 189, 248, 0.1);
  color: #38bdf8;
  border: 1px solid rgba(56, 189, 248, 0.25);
  border-radius: 999px;
  padding: 2px 8px;
  font-size: 0.72rem;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 4px;
}
.proxy-pill.locked {
  background: rgba(16, 185, 129, 0.12);
  color: #34d399;
  border-color: rgba(16, 185, 129, 0.35);
}
.proxy-pill.unconfigured {
  background: rgba(255, 255, 255, 0.04);
  color: #94a3b8;
  border-color: #334155;
}
.proxy-pill:hover { filter: brightness(1.15); }

.badge-flag {
  font-size: 0.68rem;
  padding: 1px 5px;
  border-radius: 4px;
}
.badge-flag.green { background: rgba(16, 185, 129, 0.2); color: #a7f3d0; }

/* 密码行 */
.info-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 0.82rem;
  padding: 4px 0;
}
.info-label { color: #64748b; font-size: 0.78rem; min-width: 45px; }
.info-value { color: #e2e8f0; flex: 1; }
.password-mask { letter-spacing: 2px; color: #94a3b8; }

.action-link {
  background: none;
  border: none;
  color: #38bdf8;
  font-size: 0.75rem;
  cursor: pointer;
  padding: 2px 4px;
}
.action-link:hover { text-decoration: underline; }

/* 2FA 模块 */
.totp-container {
  background: rgba(15, 23, 42, 0.6);
  border: 1px solid rgba(56, 189, 248, 0.2);
  border-radius: 8px;
  padding: 8px 12px;
  margin-top: 4px;
}

.totp-active-panel {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.totp-meta {
  display: flex;
  align-items: center;
  gap: 8px;
}

.totp-badge {
  font-size: 0.72rem;
  color: #38bdf8;
  font-weight: 700;
}

.countdown-indicator {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 0.75rem;
  color: #94a3b8;
}
.countdown-indicator.warning { color: #f43f5e; font-weight: bold; }

.progress-ring { transform: rotate(-90deg); }
.progress-ring-circle { transition: stroke-dashoffset 0.35s; }

.totp-display {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(16, 185, 129, 0.15);
  border: 1px solid rgba(16, 185, 129, 0.3);
  border-radius: 6px;
  padding: 3px 8px;
  cursor: pointer;
}
.totp-display:hover { background: rgba(16, 185, 129, 0.25); }
.totp-code {
  font-size: 0.95rem;
  font-weight: 800;
  color: #34d399;
  letter-spacing: 1px;
}
.totp-copy-btn {
  font-size: 0.7rem;
  color: #a7f3d0;
  background: rgba(0, 0, 0, 0.2);
  padding: 1px 4px;
  border-radius: 3px;
}

.totp-empty-panel {
  font-size: 0.78rem;
  color: #64748b;
  text-align: center;
  padding: 4px 0;
}

/* 完整模式专属模块 */
.full-details-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border-color, #334155);
}

.info-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}

.info-cell {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 0.78rem;
  overflow: hidden;
}
.cell-text {
  color: #cbd5e1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.cell-text.clickable:hover { color: #38bdf8; cursor: pointer; }
.text-empty { color: #475569; font-style: italic; }

.initial-2fa {
  background: rgba(255, 255, 255, 0.02);
  padding: 3px 6px;
  border-radius: 4px;
}

.dates-row {
  display: flex;
  gap: 12px;
  font-size: 0.72rem;
  color: #64748b;
}
.text-danger { color: #f43f5e; }

.notes-box {
  background: rgba(0, 0, 0, 0.2);
  border-radius: 6px;
  padding: 6px 8px;
  font-size: 0.75rem;
}
.notes-header { color: #94a3b8; font-weight: 600; margin-bottom: 2px; }
.notes-content { color: #cbd5e1; white-space: pre-wrap; word-break: break-all; }

.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }

/* 提示气泡 */
.toast-bubble {
  position: absolute;
  bottom: 8px;
  left: 50%;
  transform: translateX(-50%);
  background: rgba(15, 23, 42, 0.95);
  border: 1px solid #38bdf8;
  color: #fff;
  padding: 4px 10px;
  border-radius: 6px;
  font-size: 0.75rem;
  white-space: nowrap;
  pointer-events: none;
  box-shadow: 0 4px 12px rgba(0,0,0,0.5);
  z-index: 10;
}
.fade-enter-active, .fade-leave-active { transition: opacity 0.2s; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
</style>
