<template>
  <div class="modal-overlay" @click.self="handleClose">
    <div class="modal-card">
      <div class="modal-header">
        <div class="header-left">
          <div class="header-icon">🛡️</div>
          <div>
            <h3>Agy Studio OAuth 认证接管</h3>
            <p class="subtitle">三层隔离联动风控 · 独立硬件指纹 · 专享出口 IP</p>
          </div>
        </div>
        <button class="close-btn" @click="handleClose">×</button>
      </div>

      <div class="modal-body">
        <!-- 待接管认证请求详情卡片 -->
        <div class="oauth-info-card">
          <div class="info-tag">🎯 捕获到来自 Agy Studio 的授权请求</div>
          <div class="oauth-url mono" :title="oauthUrl">
            {{ formatOAuthUrl(oauthUrl) }}
          </div>
        </div>

        <div class="section-title">
          <span>请选择用于授权的隔离账号 (共 {{ eligibleAccounts.length }} 个)</span>
          <span class="sub-hint">选择后将启动独立 Profile 沙箱，与主机浏览器完全隔离</span>
        </div>

        <!-- 账号列表单选 -->
        <div class="accounts-scroll">
          <div
            v-for="acc in eligibleAccounts"
            :key="acc.id"
            :class="['account-option', selectedAccountId === acc.id ? 'selected' : '']"
            @click="selectAccount(acc)"
          >
            <div class="radio-circle">
              <div v-if="selectedAccountId === acc.id" class="radio-dot"></div>
            </div>

            <div class="acc-details">
              <div class="acc-main-row">
                <span class="acc-email font-medium">{{ acc.account_email }}</span>
                <span v-if="acc.account_name" class="acc-name">({{ acc.account_name }})</span>
                <span v-if="acc.node_locked" class="badge-locked" title="该账号已锁定专属出口节点">🔒 节点锁</span>
              </div>

              <div class="acc-proxy-row">
                <span v-if="acc.proxy_node" class="proxy-badge has-proxy">
                  🌐 绑定出口: {{ acc.proxy_node }}
                </span>
                <span v-else-if="acc.proxy_url" class="proxy-badge has-proxy">
                  🌐 代理端口: {{ acc.proxy_url }}
                </span>
                <span v-else class="proxy-badge no-proxy">
                  ⚡ 未分配出口 (将自动分配独立端口与海外稳定节点)
                </span>
              </div>
            </div>
          </div>

          <div v-if="eligibleAccounts.length === 0" class="empty-hint">
            保险箱中暂无 Google 账号，请先在主界面添加账号。
          </div>
        </div>

        <!-- 当前分配的网络安全策略说明 -->
        <div class="security-grid">
          <div class="sec-item">
            <span class="sec-icon">🔒</span>
            <div>
              <div class="sec-title">指纹物理隔离</div>
              <div class="sec-desc">独占 UserData 目录与硬件噪点</div>
            </div>
          </div>
          <div class="sec-item">
            <span class="sec-icon">🛡️</span>
            <div>
              <div class="sec-title">网络防泄漏</div>
              <div class="sec-desc">WebRTC 穿透阻断 + 远端 DNS</div>
            </div>
          </div>
          <div class="sec-item">
            <span class="sec-icon">⚡</span>
            <div>
              <div class="sec-title">回环穿透保障</div>
              <div class="sec-desc">直连 127.0.0.1 确保 Agy 回调秒达</div>
            </div>
          </div>
        </div>
      </div>

      <div class="modal-footer">
        <button class="btn-cancel" @click="handleClose">取消接管</button>
        <button
          class="btn-launch"
          :disabled="!selectedAccountId || isLaunching"
          @click="confirmLaunch"
        >
          <span v-if="isLaunching" class="loading-spin">⏳</span>
          <span v-else>🚀 一键以独立指纹沙箱启动授权</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue';
import type { GoogleAccount } from '../types';

const props = defineProps<{
  oauthUrl: string;
  accounts: GoogleAccount[];
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'launch', account: GoogleAccount, oauthUrl: string): void;
}>();

const selectedAccountId = ref<string>('');
const isLaunching = ref(false);

const eligibleAccounts = computed(() => {
  return props.accounts.filter(
    (a) => !a.account_type || a.account_type.toLowerCase() === 'google'
  );
});

// Auto-select first account or first account with proxy
if (eligibleAccounts.value.length > 0) {
  const withProxy = eligibleAccounts.value.find((a) => a.proxy_url || a.proxy_node);
  selectedAccountId.value = withProxy ? withProxy.id : eligibleAccounts.value[0].id;
}

function selectAccount(acc: GoogleAccount) {
  selectedAccountId.value = acc.id;
}

function formatOAuthUrl(url: string): string {
  try {
    const u = new URL(url);
    const clientId = u.searchParams.get('client_id') || '';
    const redirectUri = u.searchParams.get('redirect_uri') || '';
    const shortClient = clientId ? clientId.substring(0, 15) + '...' : 'Google Apps';
    return `Client: ${shortClient} | Callback: ${redirectUri}`;
  } catch {
    return url.length > 60 ? url.substring(0, 60) + '...' : url;
  }
}

function handleClose() {
  emit('close');
}

function confirmLaunch() {
  const acc = eligibleAccounts.value.find((a) => a.id === selectedAccountId.value);
  if (!acc) return;

  isLaunching.value = true;
  emit('launch', acc, props.oauthUrl);
}
</script>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(10, 10, 15, 0.75);
  backdrop-filter: blur(8px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 99999;
}

.modal-card {
  width: 560px;
  max-width: 95vw;
  background: #181825;
  border: 1px solid rgba(137, 180, 250, 0.25);
  border-radius: 16px;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.7);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.modal-header {
  padding: 18px 24px;
  border-bottom: 1px solid #313244;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 12px;
}

.header-icon {
  font-size: 26px;
}

.modal-header h3 {
  font-size: 17px;
  font-weight: 600;
  color: #cdd6f4;
  margin: 0;
}

.subtitle {
  font-size: 12px;
  color: #a6adc8;
  margin: 2px 0 0;
}

.close-btn {
  background: transparent;
  border: none;
  color: #6c7086;
  font-size: 24px;
  cursor: pointer;
}
.close-btn:hover {
  color: #f38ba8;
}

.modal-body {
  padding: 20px 24px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.oauth-info-card {
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 10px;
  padding: 12px 14px;
}

.info-tag {
  font-size: 12px;
  font-weight: 600;
  color: #89b4fa;
  margin-bottom: 4px;
}

.oauth-url {
  font-size: 12px;
  color: #a6adc8;
  word-break: break-all;
}

.section-title {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  font-size: 13px;
  font-weight: 600;
  color: #cdd6f4;
}

.sub-hint {
  font-size: 11px;
  font-weight: normal;
  color: #6c7086;
}

.accounts-scroll {
  max-height: 220px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-right: 4px;
}

.account-option {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  background: #1e1e2e;
  border: 1px solid #313244;
  border-radius: 10px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.account-option:hover {
  border-color: #89b4fa;
  background: #252538;
}

.account-option.selected {
  border-color: #89b4fa;
  background: rgba(137, 180, 250, 0.08);
}

.radio-circle {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  border: 2px solid #585b70;
  display: flex;
  align-items: center;
  justify-content: center;
}

.account-option.selected .radio-circle {
  border-color: #89b4fa;
}

.radio-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #89b4fa;
}

.acc-details {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.acc-main-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.acc-email {
  font-size: 14px;
  color: #cdd6f4;
}

.acc-name {
  font-size: 12px;
  color: #a6adc8;
}

.badge-locked {
  font-size: 11px;
  background: rgba(249, 226, 175, 0.15);
  color: #f9e2af;
  padding: 1px 6px;
  border-radius: 4px;
}

.acc-proxy-row {
  display: flex;
  gap: 6px;
}

.proxy-badge {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 4px;
}

.proxy-badge.has-proxy {
  background: rgba(166, 227, 161, 0.12);
  color: #a6e3a1;
}

.proxy-badge.no-proxy {
  background: rgba(147, 153, 178, 0.12);
  color: #9399b2;
}

.empty-hint {
  text-align: center;
  color: #6c7086;
  font-size: 13px;
  padding: 20px 0;
}

.security-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 10px;
  padding: 10px 12px;
}

.sec-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

.sec-icon {
  font-size: 18px;
}

.sec-title {
  font-size: 12px;
  font-weight: 600;
  color: #cdd6f4;
}

.sec-desc {
  font-size: 10px;
  color: #6c7086;
}

.modal-footer {
  padding: 16px 24px;
  border-top: 1px solid #313244;
  display: flex;
  justify-content: flex-end;
  gap: 12px;
}

.btn-cancel {
  padding: 9px 18px;
  border-radius: 8px;
  background: #313244;
  color: #cdd6f4;
  border: none;
  font-size: 13px;
  cursor: pointer;
}
.btn-cancel:hover {
  background: #45475a;
}

.btn-launch {
  padding: 9px 22px;
  border-radius: 8px;
  background: #89b4fa;
  color: #11111b;
  font-weight: 600;
  font-size: 13px;
  border: none;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 6px;
  transition: all 0.15s ease;
}
.btn-launch:hover:not(:disabled) {
  background: #b4befe;
  transform: translateY(-1px);
}
.btn-launch:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}
</style>

