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
          <div class="title-meta">
            <span class="main-title">请选择用于授权的隔离账号 (共 {{ eligibleAccounts.length }} 个)</span>
            <span class="sub-hint">选择后将启动独立 Profile 沙箱，与主机浏览器完全隔离</span>
          </div>

          <!-- OAuth 状态快捷筛选 Tab -->
          <div class="modal-filter-tabs">
            <button
              type="button"
              class="tab-btn"
              :class="{ active: filterTab === 'all' }"
              @click="filterTab = 'all'"
            >
              全部 ({{ eligibleAccounts.length }})
            </button>
            <button
              type="button"
              class="tab-btn unauth"
              :class="{ active: filterTab === 'unauth' }"
              @click="filterTab = 'unauth'"
            >
              ⚪ 待认证 ({{ unauthCount }})
            </button>
            <button
              type="button"
              class="tab-btn authed"
              :class="{ active: filterTab === 'authed' }"
              @click="filterTab = 'authed'"
            >
              🛡️ 已认证 ({{ authedCount }})
            </button>
          </div>
        </div>

        <!-- 账号列表单选 -->
        <div class="accounts-scroll">
          <div
            v-for="acc in displayAccounts"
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
                
                <!-- OAuth 认证状态指示徽章 -->
                <span
                  class="badge-oauth"
                  :class="acc.oauth_authorized ? 'authed' : 'unauth'"
                  :title="acc.oauth_authorized ? '该账号已完成 Agy OAuth 认证' : '该账号尚未进行 Agy OAuth 认证'"
                >
                  {{ acc.oauth_authorized ? '🛡️ 已完成 OAuth' : '⚪ 待认证' }}
                </span>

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
                  ⚡ 本机代理: {{ defaultAllocatedNode || '本机代理端口转发' }}
                </span>
              </div>
            </div>
          </div>

          <div v-if="displayAccounts.length === 0" class="empty-hint">
            <span v-if="filterTab === 'unauth'">🎉 所有 Google 账号均已完成 OAuth 认证！</span>
            <span v-else-if="filterTab === 'authed'">暂无已完成 OAuth 认证的账号，请切换到待认证账号。</span>
            <span v-else>保险箱中暂无 Google 账号，请先在主界面添加账号。</span>
          </div>
        </div>

        <!-- 出口节点调整与 GeoIP 对齐预览 -->
        <div v-if="selectedAccount" class="node-control-card">
          <div class="node-control-header">
            <span class="ctrl-title">🌐 出口 IP 节点调配与 GeoIP 对齐</span>
            <span class="proxy-source mono">{{ currentProxyUrl }}</span>
          </div>

          <div class="node-select-row">
            <label class="ctrl-label">出口节点:</label>
            <select v-model="activeNode" class="node-dropdown" :disabled="selectedAccount.node_locked">
              <option v-if="activeNode && !availableNodes.some(n => n.name === activeNode)" :value="activeNode">
                {{ activeNode }} (当前绑定)
              </option>
              <option v-for="node in availableNodes" :key="node.name" :value="node.name">
                [{{ node.region }}] {{ node.name }}
              </option>
            </select>
            <span v-if="selectedAccount.node_locked" class="node-lock-hint" title="如需修改请在主看板解除节点锁">🔒 已锁定</span>
          </div>

          <div class="geo-preview">
            <div class="geo-item">
              <span class="geo-label">匹配时区:</span>
              <span class="geo-val mono">{{ geoInfo.timezone }}</span>
            </div>
            <div class="geo-item">
              <span class="geo-label">匹配语言:</span>
              <span class="geo-val mono">{{ geoInfo.lang }}</span>
            </div>
            <div class="geo-item">
              <span class="geo-label">回环穿透:</span>
              <span class="geo-val green">127.0.0.1 直连</span>
            </div>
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
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import type { GoogleAccount, ProxyNode } from '../types';
import { api } from '../api';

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
const availableNodes = ref<ProxyNode[]>([]);
const defaultAllocatedUrl = ref('http://127.0.0.1:8329');
const defaultAllocatedNode = ref('');
const activeNode = ref<string>('');
const filterTab = ref<'all' | 'unauth' | 'authed'>('all');

const eligibleAccounts = computed(() => {
  return props.accounts.filter(
    (a) => !a.account_type || a.account_type.toLowerCase() === 'google'
  );
});

const authedCount = computed(() => {
  return eligibleAccounts.value.filter((a) => Boolean(a.oauth_authorized)).length;
});

const unauthCount = computed(() => {
  return eligibleAccounts.value.filter((a) => !a.oauth_authorized).length;
});

// 账号列表渲染：按筛选过滤，并对待认证账号优先置顶排列
const displayAccounts = computed(() => {
  let list = eligibleAccounts.value;
  if (filterTab.value === 'unauth') {
    list = list.filter((a) => !a.oauth_authorized);
  } else if (filterTab.value === 'authed') {
    list = list.filter((a) => Boolean(a.oauth_authorized));
  }

  // 待认证账号优先置顶展示
  return [...list].sort((a, b) => {
    const aAuth = a.oauth_authorized ? 1 : 0;
    const bAuth = b.oauth_authorized ? 1 : 0;
    if (aAuth !== bAuth) {
      return aAuth - bAuth; // 0 (未认证) 排在 1 (已认证) 之前
    }
    return (a.account_email || '').localeCompare(b.account_email || '');
  });
});

const selectedAccount = computed(() => {
  return eligibleAccounts.value.find((a) => a.id === selectedAccountId.value) || null;
});

const currentProxyUrl = computed(() => {
  if (selectedAccount.value?.proxy_url) {
    return selectedAccount.value.proxy_url;
  }
  return defaultAllocatedUrl.value;
});

// Calculate GeoIP preview from active node
const geoInfo = computed(() => {
  const n = (activeNode.value || '').toLowerCase();
  if (n.includes('hk') || n.includes('hong') || n.includes('港')) {
    return { timezone: 'Asia/Hong_Kong', lang: 'zh-HK,zh;q=0.9,en;q=0.8' };
  } else if (n.includes('jp') || n.includes('japan') || n.includes('东京') || n.includes('大阪') || n.includes('日')) {
    return { timezone: 'Asia/Tokyo', lang: 'ja-JP,ja;q=0.9,en;q=0.8' };
  } else if (n.includes('sg') || n.includes('singapore') || n.includes('狮城') || n.includes('新')) {
    return { timezone: 'Asia/Singapore', lang: 'en-SG,en;q=0.9,zh-CN;q=0.8' };
  } else if (n.includes('tw') || n.includes('taiwan') || n.includes('台')) {
    return { timezone: 'Asia/Taipei', lang: 'zh-TW,zh;q=0.9,en;q=0.8' };
  } else if (n.includes('uk') || n.includes('london') || n.includes('britain') || n.includes('英')) {
    return { timezone: 'Europe/London', lang: 'en-GB,en;q=0.9' };
  }
  return { timezone: 'America/Los_Angeles (US)', lang: 'en-US,en;q=0.9' };
});

// 默认首选：优先自动选中未完成 OAuth 且配置了代理的账号
if (eligibleAccounts.value.length > 0) {
  const unauthList = eligibleAccounts.value.filter((a) => !a.oauth_authorized);
  const preferred =
    unauthList.find((a) => a.proxy_url || a.proxy_node) ||
    unauthList[0] ||
    eligibleAccounts.value.find((a) => a.proxy_url || a.proxy_node) ||
    eligibleAccounts.value[0];
  selectedAccountId.value = preferred ? preferred.id : '';
}

watch(selectedAccount, (acc) => {
  if (acc) {
    if (acc.proxy_node) {
      activeNode.value = acc.proxy_node;
    } else {
      activeNode.value = defaultAllocatedNode.value;
    }
  }
}, { immediate: true });

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    handleClose();
  }
}

onMounted(async () => {
  window.addEventListener('keydown', handleKeydown);
  try {
    const env = await api.detectProxyEnvironment('Google');
    if (env.nodes && env.nodes.length > 0) {
      availableNodes.value = env.nodes;
      if (env.active_node) {
        defaultAllocatedNode.value = env.active_node;
      } else {
        defaultAllocatedNode.value = env.nodes[0].name;
      }
    }
    if (env.ports && env.ports.length > 0) {
      defaultAllocatedUrl.value = env.ports[0].url;
    }
    if (selectedAccount.value && !selectedAccount.value.proxy_node && defaultAllocatedNode.value) {
      activeNode.value = defaultAllocatedNode.value;
    }
  } catch (e) {
    console.warn('探测代理环境失败', e);
  }
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
});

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

async function confirmLaunch() {
  const acc = selectedAccount.value;
  if (!acc) return;

  isLaunching.value = true;

  // Build effective account with assigned proxy and node
  const effectiveAcc: GoogleAccount = {
    ...acc,
    proxy_url: acc.proxy_url || defaultAllocatedUrl.value,
    proxy_node: activeNode.value || acc.proxy_node || defaultAllocatedNode.value,
  };

  // If node or proxy was updated, persist it to vault
  if (!acc.proxy_url || acc.proxy_node !== effectiveAcc.proxy_node) {
    try {
      await api.bindAccountProxyNode(
        effectiveAcc.id,
        effectiveAcc.proxy_url,
        effectiveAcc.proxy_node,
        effectiveAcc.node_locked
      );
    } catch (_) {}
  }

  emit('launch', effectiveAcc, props.oauthUrl);
}
</script>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(10, 10, 15, 0.78);
  backdrop-filter: blur(8px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 99999;
  padding: 20px;
  box-sizing: border-box;
}

.modal-card {
  width: 988px;
  max-width: 96vw;
  max-height: 92vh;
  background: #181825;
  border: 1px solid rgba(51, 65, 85, 0.7);
  border-radius: 18px;
  box-shadow: 0 28px 80px rgba(0, 0, 0, 0.8);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.modal-header {
  flex-shrink: 0;
  padding: 28px 36px;
  border-bottom: 1px solid #313244;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 16px;
}

.header-icon {
  font-size: 40px;
}

.modal-header h3 {
  font-size: 25px;
  font-weight: 700;
  color: #cdd6f4;
  margin: 0;
}

.subtitle {
  font-size: 15px;
  color: #a6adc8;
  margin: 4px 0 0;
}

.close-btn {
  background: transparent;
  border: none;
  color: #6c7086;
  font-size: 32px;
  cursor: pointer;
  line-height: 1;
}
.close-btn:hover {
  color: #f38ba8;
}

.modal-body {
  padding: 24px 36px;
  display: flex;
  flex-direction: column;
  gap: 18px;
  overflow-y: auto;
  flex: 1;
}

.oauth-info-card {
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 14px;
  padding: 16px 22px;
}

.info-tag {
  font-size: 15px;
  font-weight: 600;
  color: #89b4fa;
  margin-bottom: 6px;
}

.oauth-url {
  font-size: 14.5px;
  color: #a6adc8;
  word-break: break-all;
}

.section-title {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}

.title-meta {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.main-title {
  font-size: 17px;
  font-weight: 700;
  color: #cdd6f4;
}

.sub-hint {
  font-size: 14px;
  font-weight: normal;
  color: #6c7086;
}

.modal-filter-tabs {
  display: flex;
  align-items: center;
  gap: 8px;
  background: rgba(0, 0, 0, 0.25);
  padding: 4px 8px;
  border-radius: 10px;
  border: 1px solid #313244;
}

.tab-btn {
  background: none;
  border: 1px solid transparent;
  color: #a6adc8;
  font-size: 14px;
  padding: 6px 14px;
  border-radius: 8px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.tab-btn:hover {
  color: #cdd6f4;
}

.tab-btn.active {
  background: rgba(137, 180, 250, 0.15);
  border-color: rgba(137, 180, 250, 0.4);
  color: #89b4fa;
  font-weight: 600;
}

.tab-btn.unauth.active {
  background: rgba(245, 158, 11, 0.18);
  border-color: rgba(245, 158, 11, 0.5);
  color: #fbbf24;
}

.tab-btn.authed.active {
  background: rgba(16, 185, 129, 0.18);
  border-color: rgba(16, 185, 129, 0.5);
  color: #34d399;
}

.accounts-scroll {
  max-height: 350px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding-right: 6px;
}

.account-option {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 15px 20px;
  background: #1e1e2e;
  border: 1px solid #313244;
  border-radius: 12px;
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
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 2px solid #585b70;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.account-option.selected .radio-circle {
  border-color: #89b4fa;
}

.radio-dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #89b4fa;
}

.acc-details {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.acc-main-row {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}

.acc-email {
  font-size: 17px;
  color: #cdd6f4;
}

.acc-name {
  font-size: 15px;
  color: #a6adc8;
}

.badge-oauth {
  font-size: 13px;
  padding: 3px 10px;
  border-radius: 6px;
  font-weight: 600;
  letter-spacing: 0.2px;
}

.badge-oauth.unauth {
  background: rgba(245, 158, 11, 0.15);
  border: 1px solid rgba(245, 158, 11, 0.45);
  color: #fbbf24;
}

.badge-oauth.authed {
  background: rgba(16, 185, 129, 0.15);
  border: 1px solid rgba(16, 185, 129, 0.45);
  color: #34d399;
}

.badge-locked {
  font-size: 13px;
  padding: 3px 9px;
  background: rgba(249, 226, 175, 0.15);
  color: #f9e2af;
  border-radius: 6px;
}

.acc-proxy-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.proxy-badge {
  font-size: 13.5px;
  border-radius: 6px;
  padding: 3px 10px;
}

.proxy-badge.has-proxy {
  background: rgba(166, 227, 161, 0.12);
  color: #a6e3a1;
}

.proxy-badge.no-proxy {
  background: rgba(203, 166, 247, 0.12);
  color: #cba6f7;
}

.node-control-card {
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 14px;
  padding: 18px 22px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.node-control-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.ctrl-title {
  font-size: 16px;
  font-weight: 600;
  color: #89b4fa;
}

.proxy-source {
  font-size: 14px;
  color: #6c7086;
}

.node-select-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.ctrl-label {
  font-size: 15px;
  color: #a6adc8;
  white-space: nowrap;
}

.node-dropdown {
  flex: 1;
  background: #1e1e2e;
  border: 1px solid #45475a;
  color: #cdd6f4;
  padding: 8px 14px;
  border-radius: 8px;
  font-size: 15px;
  outline: none;
}

.node-lock-hint {
  font-size: 14px;
  color: #f9e2af;
  white-space: nowrap;
}

.geo-preview {
  display: flex;
  align-items: center;
  justify-content: space-between;
  background: rgba(255, 255, 255, 0.03);
  padding: 10px 16px;
  border-radius: 8px;
  font-size: 14px;
}

.geo-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

.geo-label {
  color: #6c7086;
}

.geo-val {
  color: #a6adc8;
}

.geo-val.green {
  color: #a6e3a1;
  font-weight: 600;
}

.empty-hint {
  padding: 36px 28px;
  text-align: center;
  color: #a6adc8;
  font-size: 15px;
}

.security-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 14px;
  padding: 16px 20px;
}

.sec-item {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.sec-icon {
  font-size: 26px;
}

.sec-title {
  font-size: 15px;
  font-weight: 600;
  color: #cdd6f4;
}

.sec-desc {
  font-size: 13px;
  color: #6c7086;
  margin-top: 3px;
}

.modal-footer {
  flex-shrink: 0;
  padding: 20px 36px 24px;
  border-top: 1px solid #313244;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 16px;
  background: #181825;
}

.btn-cancel {
  padding: 12px 26px;
  background: #313244;
  color: #cdd6f4;
  border: none;
  border-radius: 8px;
  font-size: 16px;
  cursor: pointer;
  transition: all 0.15s ease;
}
.btn-cancel:hover {
  background: #45475a;
}

.btn-launch {
  padding: 13px 32px;
  background: linear-gradient(135deg, #89b4fa, #b4befe);
  color: #11111b;
  border: none;
  border-radius: 8px;
  font-size: 17px;
  font-weight: 600;
  cursor: pointer;
  box-shadow: 0 4px 15px rgba(137, 180, 250, 0.3);
  transition: all 0.15s ease;
}
.btn-launch:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 6px 20px rgba(137, 180, 250, 0.45);
}
.btn-launch:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.loading-spin {
  display: inline-block;
  animation: spin 1s infinite linear;
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

.mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
}
</style>
