<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content">
      <div class="modal-header">
        <div class="modal-title-group">
          <h2>🌐 代理环境与节点绑定</h2>
          <span class="account-pill">{{ account.account_email }}</span>
        </div>
        <button class="close-btn" @click="$emit('close')">×</button>
      </div>

      <div class="modal-body">
        <!-- 客户端检测状态 -->
        <div class="client-status-card" :class="{ online: proxyEnv?.controller_online }">
          <div class="status-icon">
            {{ proxyEnv?.controller_online ? '⚡' : '🔌' }}
          </div>
          <div class="status-info">
            <div class="status-title">{{ proxyEnv?.client_name || '正在检测本地代理客户端...' }}</div>
            <div class="status-desc">
              <span v-if="proxyEnv?.controller_online">
                Mihomo / Clash 外部控制器已连接，支持在启动指纹浏览器时自动切换节点
              </span>
              <span v-else>
                未检测到控制器 REST API，将仅通过本地代理端口转发网络流量
              </span>
            </div>
          </div>
          <button type="button" class="btn-refresh" :disabled="loading" @click="loadEnvironment">
            {{ loading ? '...' : '刷新' }}
          </button>
        </div>

        <!-- 当前账号节点锁定警告 -->
        <div v-if="account.node_locked && account.proxy_node" class="lock-notice-box">
          <div class="lock-notice-content">
            <span class="lock-icon">🔒</span>
            <div>
              <strong>当前账号已强锁定节点: {{ account.proxy_node }}</strong>
              <div class="lock-hint">锁定可防止频繁切换不同国家/IP导致账号风控。如需更换节点，请先解除锁定。</div>
            </div>
          </div>
          <button type="button" class="btn-unlock" @click="handleUnlockNode">
            解除锁定
          </button>
        </div>

        <!-- 代理服务器端口选择 -->
        <div class="form-section">
          <label class="section-label">本地代理端口 (Proxy Port / URL)</label>
          <div class="port-chips">
            <button
              v-for="p in proxyEnv?.ports || []"
              :key="p.url"
              type="button"
              class="port-chip"
              :class="{ active: selectedProxyUrl === p.url }"
              @click="selectedProxyUrl = p.url"
            >
              {{ p.label }}
            </button>
            <button
              type="button"
              class="port-chip"
              :class="{ active: isCustomUrl }"
              @click="isCustomUrl = true"
            >
              + 自定义
            </button>
          </div>
          <input
            v-if="isCustomUrl"
            type="text"
            v-model="selectedProxyUrl"
            placeholder="http://127.0.0.1:7890 或 socks5://127.0.0.1:10808"
            class="custom-port-input mono"
          />
        </div>

        <!-- 节点选择区域 -->
        <div class="form-section">
          <div class="section-header-row">
            <label class="section-label">可用节点选择 ({{ filteredNodes.length }})</label>
            <input
              type="text"
              v-model="searchKeyword"
              placeholder="搜索节点名称..."
              class="node-search-input"
            />
          </div>

          <!-- 地区筛选标签栏 -->
          <div class="region-tabs">
            <button
              v-for="tab in regionTabs"
              :key="tab"
              type="button"
              class="region-tab"
              :class="{ active: activeRegionTab === tab }"
              @click="activeRegionTab = tab"
            >
              {{ tab }}
            </button>
          </div>

          <!-- 节点列表 -->
          <div class="node-list-box">
            <div
              v-for="node in filteredNodes"
              :key="node.name"
              class="node-item"
              :class="{ selected: selectedNode === node.name }"
              @click="handleSelectNode(node.name)"
            >
              <div class="node-left">
                <input
                  type="radio"
                  :checked="selectedNode === node.name"
                  name="selected_node"
                  class="node-radio"
                />
                <span class="node-name">{{ node.name }}</span>
              </div>
              <div class="node-right">
                <span class="node-type mono">{{ node.node_type }}</span>
                <span v-if="node.delay" class="node-delay mono" :class="getDelayClass(node.delay)">
                  {{ node.delay }}ms
                </span>
              </div>
            </div>

            <div v-if="filteredNodes.length === 0" class="no-nodes-hint">
              未找到匹配的代理节点（可在 Clash 客户端内刷新订阅或检查控制器连接）
            </div>
          </div>
        </div>

        <!-- 锁定选项 -->
        <div class="lock-toggle-row">
          <label class="checkbox-label">
            <input type="checkbox" v-model="lockNode" :disabled="account.node_locked && account.proxy_node !== selectedNode" />
            <span class="checkbox-title">为此账号强锁定该节点</span>
          </label>
          <span class="toggle-desc">启动独立指纹浏览器前，自动将 Clash 对应策略组切换至此节点</span>
        </div>
      </div>

      <div class="modal-footer">
        <button type="button" class="btn-cancel" @click="$emit('close')">取消</button>
        <button
          type="button"
          class="btn-save"
          :disabled="saving"
          @click="handleSave(false)"
        >
          保存绑定
        </button>
        <button
          type="button"
          class="btn-save-launch"
          :disabled="saving"
          @click="handleSave(true)"
        >
          🚀 保存并启动浏览器
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue';
import type { GoogleAccount, ProxyEnvironment } from '../types';
import { api } from '../api';

const props = defineProps<{
  account: GoogleAccount;
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'updated', account: GoogleAccount): void;
  (e: 'launch', account: GoogleAccount): void;
}>();

const loading = ref(false);
const saving = ref(false);
const proxyEnv = ref<ProxyEnvironment | null>(null);

const selectedProxyUrl = ref(props.account.proxy_url || 'http://127.0.0.1:7890');
const isCustomUrl = ref(false);
const selectedNode = ref(props.account.proxy_node || '');
const lockNode = ref<boolean>(props.account.node_locked ?? true);
const searchKeyword = ref('');
const activeRegionTab = ref('全部');

const regionTabs = ['全部', '🇸🇬 新加坡', '🇺🇸 美国', '🇯🇵 日本', '🇨🇳 台湾', '🇭🇰 香港', '🇰🇷 韩国', '其他'];

async function loadEnvironment() {
  loading.value = true;
  try {
    const env = await api.detectProxyEnvironment(props.account.account_type);
    proxyEnv.value = env;
    if (!props.account.proxy_url && env.ports.length > 0) {
      selectedProxyUrl.value = env.ports[0].url;
    }
    if (!selectedNode.value && env.nodes.length > 0) {
      selectedNode.value = env.nodes[0].name;
    }
  } catch (e) {
    console.warn('Proxy environment detection failed', e);
  } finally {
    loading.value = false;
  }
}

const filteredNodes = computed(() => {
  if (!proxyEnv.value?.nodes) return [];
  let list = proxyEnv.value.nodes;

  if (activeRegionTab.value !== '全部') {
    list = list.filter((n) => n.region.includes(activeRegionTab.value.replace(/^[^\s]+\s*/, '')));
  }

  if (searchKeyword.value.trim()) {
    const kw = searchKeyword.value.trim().toLowerCase();
    list = list.filter((n) => n.name.toLowerCase().includes(kw));
  }

  return list;
});

function handleSelectNode(nodeName: string) {
  if (props.account.node_locked && props.account.proxy_node && props.account.proxy_node !== nodeName) {
    alert('当前账号已锁定节点，请先点击上方的“解除锁定”后再选择新节点');
    return;
  }
  selectedNode.value = nodeName;
}

function getDelayClass(delay?: number | null) {
  if (!delay) return '';
  if (delay < 80) return 'fast';
  if (delay < 180) return 'medium';
  return 'slow';
}

async function handleUnlockNode() {
  try {
    const updated = await api.setAccountNodeLock(props.account.id, false);
    emit('updated', updated);
    lockNode.value = false;
  } catch (err: unknown) {
    alert(`解除锁定失败: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function handleSave(andLaunch: boolean) {
  saving.value = true;
  try {
    const updated = await api.bindAccountProxyNode(
      props.account.id,
      selectedProxyUrl.value.trim(),
      selectedNode.value.trim(),
      lockNode.value
    );
    emit('updated', updated);

    if (andLaunch) {
      emit('launch', updated);
    }
    emit('close');
  } catch (err: unknown) {
    alert(`保存代理绑定失败: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    saving.value = false;
  }
}

onMounted(() => {
  loadEnvironment();
});
</script>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.7);
  backdrop-filter: blur(4px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
  padding: 16px;
}

.modal-content {
  background: var(--bg-card, #1e293b);
  border: 1px solid var(--border-color, #334155);
  border-radius: 14px;
  width: 100%;
  max-width: 640px;
  max-height: 90vh;
  display: flex;
  flex-direction: column;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.5);
}

.modal-header {
  padding: 16px 20px;
  border-bottom: 1px solid var(--border-color, #334155);
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.modal-title-group {
  display: flex;
  align-items: center;
  gap: 10px;
}
.modal-header h2 {
  font-size: 1.1rem;
  font-weight: 700;
  color: #f8fafc;
  margin: 0;
}
.account-pill {
  font-size: 0.75rem;
  background: rgba(56, 189, 248, 0.15);
  color: #38bdf8;
  padding: 2px 8px;
  border-radius: 999px;
  font-family: monospace;
}

.close-btn {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 1.4rem;
  cursor: pointer;
  padding: 2px 6px;
}

.modal-body {
  padding: 16px 20px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.client-status-card {
  display: flex;
  align-items: center;
  gap: 12px;
  background: rgba(15, 23, 42, 0.6);
  border: 1px solid var(--border-color, #334155);
  border-radius: 10px;
  padding: 10px 14px;
}
.client-status-card.online {
  border-color: rgba(16, 185, 129, 0.35);
  background: rgba(16, 185, 129, 0.08);
}
.status-icon { font-size: 1.5rem; }
.status-info { flex: 1; }
.status-title { font-weight: 700; font-size: 0.88rem; color: #f8fafc; }
.status-desc { font-size: 0.75rem; color: #94a3b8; margin-top: 2px; }

.btn-refresh {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  padding: 4px 10px;
  border-radius: 6px;
  font-size: 0.75rem;
  cursor: pointer;
}

.lock-notice-box {
  background: rgba(244, 63, 94, 0.12);
  border: 1px solid rgba(244, 63, 94, 0.3);
  border-radius: 8px;
  padding: 10px 14px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}
.lock-notice-content {
  display: flex;
  align-items: center;
  gap: 8px;
  color: #fecdd3;
  font-size: 0.8rem;
}
.lock-icon { font-size: 1.3rem; }
.lock-hint { font-size: 0.72rem; color: #fda4af; margin-top: 2px; }
.btn-unlock {
  background: #e11d48;
  color: #fff;
  border: none;
  border-radius: 6px;
  padding: 4px 10px;
  font-size: 0.75rem;
  cursor: pointer;
  white-space: nowrap;
}

.form-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.section-label {
  font-size: 0.8rem;
  font-weight: 600;
  color: #94a3b8;
}

.port-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.port-chip {
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  border-radius: 6px;
  padding: 5px 10px;
  font-size: 0.78rem;
  cursor: pointer;
}
.port-chip.active {
  background: rgba(56, 189, 248, 0.15);
  border-color: #38bdf8;
  color: #38bdf8;
  font-weight: 600;
}
.custom-port-input {
  background: #0f172a;
  border: 1px solid var(--border-color, #334155);
  border-radius: 6px;
  padding: 7px 10px;
  color: #f8fafc;
  font-size: 0.82rem;
}

.section-header-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.node-search-input {
  background: #0f172a;
  border: 1px solid var(--border-color, #334155);
  border-radius: 6px;
  padding: 4px 8px;
  font-size: 0.78rem;
  color: #f8fafc;
  width: 160px;
}

.region-tabs {
  display: flex;
  gap: 4px;
  overflow-x: auto;
  padding-bottom: 2px;
}
.region-tab {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 0.75rem;
  padding: 4px 8px;
  border-radius: 6px;
  cursor: pointer;
  white-space: nowrap;
}
.region-tab.active {
  background: rgba(255, 255, 255, 0.08);
  color: #38bdf8;
  font-weight: 600;
}

.node-list-box {
  max-height: 200px;
  overflow-y: auto;
  border: 1px solid var(--border-color, #334155);
  border-radius: 8px;
  background: #0f172a;
}
.node-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  border-bottom: 1px solid rgba(51, 65, 85, 0.4);
  cursor: pointer;
  font-size: 0.8rem;
}
.node-item:hover { background: rgba(56, 189, 248, 0.05); }
.node-item.selected {
  background: rgba(56, 189, 248, 0.12);
}
.node-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.node-radio { cursor: pointer; }
.node-name {
  color: #f8fafc;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.node-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.node-type {
  font-size: 0.68rem;
  color: #64748b;
  text-transform: uppercase;
}
.node-delay {
  font-size: 0.72rem;
  padding: 1px 4px;
  border-radius: 4px;
}
.node-delay.fast { color: #34d399; }
.node-delay.medium { color: #fbbf24; }
.node-delay.slow { color: #f43f5e; }

.no-nodes-hint {
  padding: 24px;
  text-align: center;
  font-size: 0.78rem;
  color: #64748b;
}

.lock-toggle-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
  background: rgba(255, 255, 255, 0.02);
  padding: 10px 12px;
  border-radius: 8px;
  border: 1px dashed var(--border-color, #334155);
}
.checkbox-label {
  display: flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
}
.checkbox-title { font-weight: 600; font-size: 0.82rem; color: #e2e8f0; }
.toggle-desc { font-size: 0.72rem; color: #94a3b8; }

.modal-footer {
  padding: 14px 20px;
  border-top: 1px solid var(--border-color, #334155);
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.btn-cancel {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid var(--border-color, #334155);
  color: #cbd5e1;
  padding: 7px 14px;
  border-radius: 6px;
  font-size: 0.82rem;
  cursor: pointer;
}
.btn-save {
  background: rgba(56, 189, 248, 0.15);
  border: 1px solid #38bdf8;
  color: #38bdf8;
  padding: 7px 16px;
  border-radius: 6px;
  font-size: 0.82rem;
  font-weight: 600;
  cursor: pointer;
}
.btn-save-launch {
  background: #0284c7;
  border: none;
  color: #fff;
  padding: 7px 18px;
  border-radius: 6px;
  font-size: 0.82rem;
  font-weight: 700;
  cursor: pointer;
}
.btn-save-launch:hover { background: #0369a1; }
.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }
</style>
