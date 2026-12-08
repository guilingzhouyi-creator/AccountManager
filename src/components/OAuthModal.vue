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

        <!-- 绿框: 模糊搜索输入区 -->
        <div class="header-search-bar">
          <span class="search-icon">🔍</span>
          <input
            v-model="searchQuery"
            type="text"
            class="header-search-input"
            placeholder="模糊搜索账号 / 别名 / 节点 / 备注..."
            @keydown.stop
          />
          <button
            v-if="searchQuery"
            type="button"
            class="clear-search-btn"
            title="清空搜索"
            @click="searchQuery = ''"
          >
            ×
          </button>
        </div>

        <button class="close-btn" @click="handleClose">×</button>
      </div>

      <div class="modal-body">
        <!-- 白框: 待接管认证请求详情卡片 (等比例缩小20%) -->
        <div class="oauth-info-card">
          <div class="info-tag">🎯 捕获到来自 Agy Studio 的授权请求</div>
          <div class="oauth-url mono" :title="oauthUrl">
            {{ formatOAuthUrl(oauthUrl) }}
          </div>
        </div>

        <div class="section-title">
          <div class="title-meta">
            <span class="main-title">
              请选择用于授权的隔离账号 (共 {{ eligibleAccounts.length }} 个<template
                v-if="searchQuery"
              >，匹配 {{ displayAccounts.length }} 个</template>)
            </span>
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

        <!-- 中间账号列表: 紧凑化以容纳更多行号预览 -->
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
                  :title="acc.oauth_authorized ? '已完成 Agy OAuth 认证' : '尚未进行 Agy OAuth 认证'"
                >
                  {{ acc.oauth_authorized ? '🛡️ 已完成 OAuth' : '⚪ 待认证' }}
                </span>

                <span
                  v-if="acc.node_locked"
                  class="badge-locked"
                  title="该账号已锁定专属出口节点"
                >
                  🔒 节点锁
                </span>
              </div>

              <div class="acc-proxy-row">
                <span v-if="acc.proxy_node" class="proxy-badge has-proxy">
                  🌐 绑定出口: {{ acc.proxy_node }}
                </span>
                <span v-else-if="acc.proxy_url" class="proxy-badge has-proxy">
                  🌐 代理端口: {{ acc.proxy_url }}
                </span>
                <span v-else class="proxy-badge no-proxy">
                  ⚡ 本机订阅: {{ defaultAllocatedNode || currentProxyUrl || '直连（未检测到代理）' }}
                </span>
              </div>
            </div>
          </div>

          <div v-if="displayAccounts.length === 0" class="empty-hint">
            <span v-if="searchQuery">🔍 未找到与 "{{ searchQuery }}" 匹配的隔离账号。</span>
            <span v-else-if="filterTab === 'unauth'">🎉 所有账号均已完成 OAuth 认证！</span>
            <span v-else-if="filterTab === 'authed'">暂无已完成 OAuth 认证账号，请切换到待认证。</span>
            <span v-else>保险箱中暂无账号，请先在主界面添加账号。</span>
          </div>
        </div>

        <!-- 黄框缩小至蓝框区域: 出口节点调配与 GeoIP 对齐紧凑内联条 -->
        <div v-if="selectedAccount" class="node-control-compact">
          <div class="compact-left">
            <div class="ctrl-row">
              <span class="ctrl-title">🌐 出口节点:</span>
              <select
                v-model="activeNode"
                class="node-dropdown"
                :disabled="selectedAccount.node_locked"
              >
                <option
                  v-if="activeNode && !availableNodes.some(n => n.name === activeNode)"
                  :value="activeNode"
                >
                  {{ activeNode }} (当前绑定)
                </option>
                <option v-for="node in availableNodes" :key="node.name" :value="node.name">
                  [{{ node.region }}] {{ node.name }}
                </option>
              </select>
              <span
                v-if="selectedAccount.node_locked"
                class="node-lock-hint"
                title="如需修改请在主看板解除节点锁"
              >
                🔒 已锁定
              </span>
              <span
                class="proxy-source mono"
                :title="currentProxyUrl || '直连（未检测到活跃本地代理端口）'"
              >
                {{ currentProxyUrl || '直连（未检测到代理）' }}
              </span>
            </div>
          </div>

          <div class="geo-preview-compact">
            <span class="geo-tag" :title="'匹配时区: ' + geoInfo.timezone">
              🕒 {{ geoInfo.timezone }}
            </span>
            <span class="geo-tag" :title="'匹配语言: ' + geoInfo.lang">
              🌐 {{ geoInfo.lang }}
            </span>
            <span class="geo-tag green" title="本地 OAuth 回调直连穿透">⚡ 127.0.0.1 直连</span>
          </div>
        </div>
      </div>

      <div class="modal-footer">
        <button class="btn-cancel" @click="handleClose">取消接管</button>
        <button
          class="btn-launch"
          :disabled="!selectedAccountId || busy || isPreparingLaunch"
          @click="confirmLaunch"
        >
          <span v-if="busy || isPreparingLaunch" class="loading-spin">⏳</span>
          <span v-else>🚀 一键以独立指纹沙箱启动授权</span>
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import type { AccountEntity, ProxyNode, ProxyPortInfo } from '../types';
import { api } from '../api';

const props = withDefaults(
  defineProps<{
    oauthUrl: string;
    accounts: AccountEntity[];
    busy?: boolean;
  }>(),
  {
    busy: false,
  }
);

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'launch', account: AccountEntity, oauthUrl: string): void;
}>();

const selectedAccountId = ref<string>('');
const searchQuery = ref<string>('');
const isPreparingLaunch = ref(false);
const availableNodes = ref<ProxyNode[]>([]);
const detectedPorts = ref<ProxyPortInfo[]>([]);
const proxyProbeDone = ref(false);
const defaultAllocatedUrl = ref('');
const defaultAllocatedNode = ref('');
const activeNode = ref<string>('');
const filterTab = ref<'all' | 'unauth' | 'authed'>('all');
const resolvedGeo = ref<{ timezone: string; lang: string }>({
  timezone: 'America/Los_Angeles',
  lang: 'en-US,en;q=0.9',
});
let geoPreviewSeq = 0;

function isLoopbackProxyUrl(url: string): boolean {
  const raw = url.trim().toLowerCase();
  if (!raw) return false;
  const hostPart = raw.replace(/^[a-z0-9+.-]+:\/\//, '').split('/')[0] || '';
  return (
    hostPart.startsWith('127.0.0.1:') ||
    hostPart === '127.0.0.1' ||
    hostPart.startsWith('localhost:') ||
    hostPart === 'localhost' ||
    hostPart.startsWith('[::1]')
  );
}

const eligibleAccounts = computed(() => {
  return props.accounts.filter((a) => {
    const t = (a.account_type || '').trim().toLowerCase();
    return !t || t === 'google' || t === 'general';
  });
});

const authedCount = computed(() => {
  return eligibleAccounts.value.filter((a) => Boolean(a.oauth_authorized)).length;
});

const unauthCount = computed(() => {
  return eligibleAccounts.value.filter((a) => !a.oauth_authorized).length;
});

// 账号列表渲染：按筛选和模糊搜索过滤，并对待认证账号优先置顶排列
const displayAccounts = computed(() => {
  let list = eligibleAccounts.value;
  if (filterTab.value === 'unauth') {
    list = list.filter((a) => !a.oauth_authorized);
  } else if (filterTab.value === 'authed') {
    list = list.filter((a) => Boolean(a.oauth_authorized));
  }

  const query = searchQuery.value.trim().toLowerCase();
  if (query) {
    list = list.filter((a) => {
      const email = (a.account_email || '').toLowerCase();
      const name = (a.account_name || '').toLowerCase();
      const group = (a.group || '').toLowerCase();
      const proxy = (a.proxy_node || a.proxy_url || '').toLowerCase();
      const notes = (a.notes || '').toLowerCase();
      return (
        email.includes(query) ||
        name.includes(query) ||
        group.includes(query) ||
        proxy.includes(query) ||
        notes.includes(query)
      );
    });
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
  const saved = (selectedAccount.value?.proxy_url || '').trim();
  if (saved) {
    if (
      proxyProbeDone.value &&
      detectedPorts.value.length > 0 &&
      isLoopbackProxyUrl(saved) &&
      !detectedPorts.value.some((p) => p.url === saved)
    ) {
      return defaultAllocatedUrl.value;
    }
    return saved;
  }
  return defaultAllocatedUrl.value;
});

const geoInfo = computed(() => resolvedGeo.value);

async function refreshGeoPreview() {
  const seq = ++geoPreviewSeq;
  const node = (activeNode.value || '').trim();
  const proxyUrl = (currentProxyUrl.value || '').trim();
  const shouldProbeOnline = !node && proxyProbeDone.value && Boolean(proxyUrl);
  try {
    const prof = await api.resolveGeoPreview(node, proxyUrl, shouldProbeOnline);
    if (seq !== geoPreviewSeq) return;
    resolvedGeo.value = {
      timezone: prof.timezone,
      lang: prof.accept_languages,
    };
  } catch {
    // 保留现有预览，避免阻塞交互
  }
}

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

// 搜索结果过滤变动时自动跟随选中有效项
watch(displayAccounts, (newList) => {
  if (newList.length > 0 && !newList.some((a) => a.id === selectedAccountId.value)) {
    selectedAccountId.value = newList[0].id;
  }
});

function handleKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape' && !e.defaultPrevented) {
    e.preventDefault();
    handleClose();
  }
}

watch(
  [activeNode, currentProxyUrl, proxyProbeDone],
  () => {
    void refreshGeoPreview();
  },
  { immediate: true }
);

onMounted(async () => {
  window.addEventListener('keydown', handleKeydown);
  try {
    const env = await api.detectProxyEnvironment('Google');
    detectedPorts.value = env.ports || [];
    if (env.nodes && env.nodes.length > 0) {
      availableNodes.value = env.nodes;
      defaultAllocatedNode.value = env.active_node || env.nodes[0].name;
    }
    if (env.ports && env.ports.length > 0) {
      defaultAllocatedUrl.value = env.ports[0].url;
    } else {
      defaultAllocatedUrl.value = '';
    }
    if (selectedAccount.value && !selectedAccount.value.proxy_node && defaultAllocatedNode.value) {
      activeNode.value = defaultAllocatedNode.value;
    }
  } catch (e) {
    console.warn('探测代理环境失败', e);
  } finally {
    proxyProbeDone.value = true;
  }
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
});

function selectAccount(acc: AccountEntity) {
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
  if (props.busy || isPreparingLaunch.value) return;
  const acc = selectedAccount.value;
  if (!acc) return;

  isPreparingLaunch.value = true;
  try {
    const liveUrl = currentProxyUrl.value || defaultAllocatedUrl.value;
    const effectiveAcc: AccountEntity = {
      ...acc,
      proxy_url: liveUrl,
      proxy_node: activeNode.value || acc.proxy_node || defaultAllocatedNode.value,
    };

    // Persist when proxy URL healed/assigned or node binding changed
    if (acc.proxy_url !== effectiveAcc.proxy_url || acc.proxy_node !== effectiveAcc.proxy_node) {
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
  } finally {
    isPreparingLaunch.value = false;
  }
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
  padding: 16px;
  box-sizing: border-box;
}

.modal-card {
  width: 988px;
  max-width: 96vw;
  max-height: 94vh;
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
  padding: 18px 28px;
  border-bottom: 1px solid #313244;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-shrink: 0;
}

.header-icon {
  font-size: 32px;
}

.modal-header h3 {
  font-size: 20px;
  font-weight: 700;
  color: #cdd6f4;
  margin: 0;
}

.subtitle {
  font-size: 13px;
  color: #a6adc8;
  margin: 2px 0 0;
}

/* 绿框: 顶部模糊搜索框 */
.header-search-bar {
  flex: 1;
  max-width: 320px;
  display: flex;
  align-items: center;
  background: #11111b;
  border: 1px solid #45475a;
  border-radius: 10px;
  padding: 6px 12px;
  gap: 8px;
  transition: all 0.2s ease;
}

.header-search-bar:focus-within {
  border-color: #89b4fa;
  box-shadow: 0 0 0 2px rgba(137, 180, 250, 0.2);
  background: #181825;
}

.search-icon {
  font-size: 14px;
  color: #6c7086;
}

.header-search-input {
  flex: 1;
  background: transparent;
  border: none;
  outline: none;
  color: #cdd6f4;
  font-size: 13.5px;
}

.header-search-input::placeholder {
  color: #6c7086;
}

.clear-search-btn {
  background: transparent;
  border: none;
  color: #6c7086;
  font-size: 16px;
  cursor: pointer;
  line-height: 1;
  padding: 0;
}

.clear-search-btn:hover {
  color: #f38ba8;
}

.close-btn {
  background: transparent;
  border: none;
  color: #6c7086;
  font-size: 28px;
  cursor: pointer;
  line-height: 1;
}

.close-btn:hover {
  color: #f38ba8;
}

.modal-body {
  padding: 16px 28px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow-y: auto;
  flex: 1;
}

/* 白框: 等比例缩小 20% 的认证请求信息卡片 */
.oauth-info-card {
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 10px;
  padding: 10px 16px;
}

.info-tag {
  font-size: 12px;
  font-weight: 600;
  color: #89b4fa;
  margin-bottom: 4px;
}

.oauth-url {
  font-size: 11.5px;
  color: #a6adc8;
  word-break: break-all;
  line-height: 1.35;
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
  gap: 2px;
}

.main-title {
  font-size: 15px;
  font-weight: 700;
  color: #cdd6f4;
}

.sub-hint {
  font-size: 12.5px;
  font-weight: normal;
  color: #6c7086;
}

.modal-filter-tabs {
  display: flex;
  align-items: center;
  gap: 6px;
  background: rgba(0, 0, 0, 0.25);
  padding: 3px 6px;
  border-radius: 8px;
  border: 1px solid #313244;
}

.tab-btn {
  background: none;
  border: 1px solid transparent;
  color: #a6adc8;
  font-size: 12.5px;
  padding: 4px 10px;
  border-radius: 6px;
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

/* 账号列表: 扩容高度与紧凑化，容纳多行号预览 */
.accounts-scroll {
  max-height: 480px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-right: 6px;
}

.account-option {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 9px 14px;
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
  flex-shrink: 0;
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
  gap: 3px;
}

.acc-main-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.acc-email {
  font-size: 14.5px;
  color: #cdd6f4;
}

.acc-name {
  font-size: 13px;
  color: #a6adc8;
}

.badge-oauth {
  font-size: 11.5px;
  padding: 2px 7px;
  border-radius: 5px;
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
  font-size: 11.5px;
  padding: 2px 6px;
  background: rgba(249, 226, 175, 0.15);
  color: #f9e2af;
  border-radius: 5px;
}

.acc-proxy-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.proxy-badge {
  font-size: 12px;
  border-radius: 5px;
  padding: 2px 8px;
}

.proxy-badge.has-proxy {
  background: rgba(166, 227, 161, 0.12);
  color: #a6e3a1;
}

.proxy-badge.no-proxy {
  background: rgba(203, 166, 247, 0.12);
  color: #cba6f7;
}

.empty-hint {
  padding: 28px 20px;
  text-align: center;
  color: #a6adc8;
  font-size: 13.5px;
}

/* 黄框缩小至蓝框: 出口节点紧凑条 */
.node-control-compact {
  background: #11111b;
  border: 1px solid #313244;
  border-radius: 10px;
  padding: 8px 14px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.compact-left {
  display: flex;
  align-items: center;
  gap: 12px;
}

.ctrl-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.ctrl-title {
  font-size: 13px;
  font-weight: 600;
  color: #89b4fa;
  white-space: nowrap;
}

.node-dropdown {
  background: #1e1e2e;
  border: 1px solid #45475a;
  color: #cdd6f4;
  padding: 4px 8px;
  border-radius: 6px;
  font-size: 12.5px;
  outline: none;
  max-width: 260px;
}

.node-lock-hint {
  font-size: 12px;
  color: #f9e2af;
  white-space: nowrap;
}

.proxy-source {
  font-size: 12px;
  color: #6c7086;
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.geo-preview-compact {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.geo-tag {
  font-size: 11.5px;
  color: #a6adc8;
  background: rgba(255, 255, 255, 0.04);
  padding: 3px 7px;
  border-radius: 5px;
  white-space: nowrap;
}

.geo-tag.green {
  color: #a6e3a1;
  font-weight: 600;
  background: rgba(166, 227, 161, 0.1);
}

.modal-footer {
  flex-shrink: 0;
  padding: 14px 28px 16px;
  border-top: 1px solid #313244;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 12px;
  background: #181825;
}

.btn-cancel {
  padding: 9px 20px;
  background: #313244;
  color: #cdd6f4;
  border: none;
  border-radius: 8px;
  font-size: 14.5px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.btn-cancel:hover {
  background: #45475a;
}

.btn-launch {
  padding: 10px 24px;
  background: linear-gradient(135deg, #89b4fa, #b4befe);
  color: #11111b;
  border: none;
  border-radius: 8px;
  font-size: 15px;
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
