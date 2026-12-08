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
                {{ proxyEnv.client_name }}，支持保存时自动切换策略组并联动指纹沙箱
              </span>
              <span v-else-if="proxyEnv?.detected_clients && proxyEnv.detected_clients.some(c => c.is_running)">
                已检测到客户端运行中，通过本地代理端口转发网络流量并提取订阅节点
              </span>
              <span v-else-if="proxyEnv?.nodes && proxyEnv.nodes.length > 0">
                通过本地代理端口转发网络流量，已同步读取本地代理订阅节点列表
              </span>
              <span v-else>
                未检测到运行中的代理客户端，可通过下方输入框手动指定代理端口与节点
              </span>
            </div>
          </div>
          <button type="button" class="btn-refresh" :disabled="loading" @click="loadEnvironment">
            {{ loading ? '...' : '刷新探测' }}
          </button>
        </div>

        <!-- 已嗅探到的代理客户端环境标签栏 -->
        <div v-if="proxyEnv?.detected_clients && proxyEnv.detected_clients.length > 0" class="detected-clients-bar">
          <span class="detected-label">探针嗅探结果:</span>
          <div class="detected-chips">
            <div
              v-for="c in proxyEnv.detected_clients"
              :key="c.id"
              class="detected-chip"
              :class="{ running: c.is_running, installed: !c.is_running && c.config_found }"
            >
              <span class="chip-status-dot"></span>
              <span class="chip-name">{{ c.name }}</span>
              <span class="chip-badge">{{ c.is_running ? '运行中' : '已安装' }}</span>
            </div>
            <div v-if="proxyEnv?.system_proxy?.pac_url" class="detected-chip pac" :title="proxyEnv.system_proxy.pac_url">
              <span class="chip-status-dot pac-dot"></span>
              <span class="chip-name">PAC 模式</span>
            </div>
          </div>
        </div>

        <!-- 当前账号节点锁定提示 -->
        <div v-if="account.node_locked && account.proxy_node" class="lock-notice-box">
          <div class="lock-notice-content">
            <span class="lock-icon">🔒</span>
            <div>
              <strong>当前账号已锁定节点: {{ account.proxy_node }}</strong>
              <div class="lock-hint">锁定可防止频繁切换不同出口 IP 导致账号风控。可直接在下方选择新节点并保存以完成安全换绑。</div>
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
              :class="{ active: selectedProxyUrl === p.url && !isCustomUrl }"
              @click="selectedProxyUrl = p.url; isCustomUrl = false"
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
            placeholder="留空则自动适配本机活跃订阅端口 (如 http://127.0.0.1:<端口>)"
            class="custom-port-input mono"
          />
        </div>

        <!-- 当前绑定的节点名称 / 自定义节点 -->
        <div class="form-section">
          <div class="section-header-row">
            <label class="section-label">当前绑定的节点名称 (Clash 映射目标)</label>
            <span v-if="selectedNode" class="node-bound-tag" :title="selectedNode">
              已选: {{ selectedNode }}
            </span>
          </div>
          <div class="node-input-row">
            <input
              type="text"
              v-model="selectedNode"
              :placeholder="proxyEnv?.active_node ? `当前活跃节点: ${proxyEnv.active_node}` : '从下方点选或输入本机客户端对应的节点名称...'"
              class="custom-node-input mono"
            />
            <button
              v-if="selectedNode"
              type="button"
              class="btn-clear-node"
              @click="selectedNode = ''"
              title="清空当前节点绑定"
            >
              清空
            </button>
          </div>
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

          <!-- 地区筛选标签栏 (以本机实际探测到的节点分类为准，完全动态泛化) -->
          <div class="region-tabs" v-if="dynamicRegionTabs.length > 1">
            <button
              v-for="tab in dynamicRegionTabs"
              :key="tab"
              type="button"
              class="region-tab"
              :class="{ active: activeRegionTab === tab }"
              @click="activeRegionTab = tab"
            >
              {{ tab }}
              <span class="tab-count mono">({{ getNodeCountByRegion(tab) }})</span>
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
                <span class="node-name" :title="node.name">{{ node.name }}</span>
              </div>
              <div class="node-right">
                <span class="node-type mono">{{ node.node_type }}</span>
                <span v-if="node.delay" class="node-delay mono" :class="getDelayClass(node.delay)">
                  {{ node.delay }}ms
                </span>
              </div>
            </div>

            <div v-if="filteredNodes.length === 0" class="no-nodes-hint">
              未找到匹配的代理节点（可在上方输入框中直接手动输入 Clash 节点名进行保存）
            </div>
          </div>
        </div>

        <!-- 锁定选项 -->
        <div class="lock-toggle-row">
          <label class="checkbox-label">
            <input type="checkbox" v-model="lockNode" />
            <span class="checkbox-title">为此账号强锁定该节点</span>
          </label>
          <span class="toggle-desc">启动独立指纹浏览器前，自动将 Clash 对应策略组切换映射至此节点</span>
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

const selectedProxyUrl = ref(props.account.proxy_url || '');
const isCustomUrl = ref(false);
const selectedNode = ref(props.account.proxy_node || '');
const lockNode = ref<boolean>(props.account.node_locked ?? true);
const searchKeyword = ref('');
const activeRegionTab = ref('全部');

// 动态提取本机 Clash 实际返回的所有地区/分类，彻底杜绝硬编码
const dynamicRegionTabs = computed(() => {
  const tabs = new Set<string>();
  if (proxyEnv.value?.nodes) {
    for (const node of proxyEnv.value.nodes) {
      if (node.region && node.region.trim()) {
        tabs.add(node.region.trim());
      }
    }
  }
  const list = Array.from(tabs).sort((a, b) => {
    if (a.includes('其他')) return 1;
    if (b.includes('其他')) return -1;
    return a.localeCompare(b, 'zh-Hans-CN');
  });
  return ['全部', ...list];
});

function getNodeCountByRegion(tab: string): number {
  if (!proxyEnv.value?.nodes) return 0;
  if (tab === '全部') return proxyEnv.value.nodes.length;
  return proxyEnv.value.nodes.filter((n) => n.region === tab).length;
}

async function loadEnvironment() {
  loading.value = true;
  try {
    const env = await api.detectProxyEnvironment(props.account.account_type);
    proxyEnv.value = env;
    const saved = (selectedProxyUrl.value || '').trim();
    const savedHost = saved.replace(/^[a-z0-9+.-]+:\/\//i, '').split('/')[0]?.toLowerCase() || '';
    const isSavedLoopback =
      savedHost.startsWith('127.0.0.1') ||
      savedHost.startsWith('localhost') ||
      savedHost.startsWith('[::1]');
    const savedStillLive = env.ports.some((p) => p.url === saved);
    if (
      env.ports.length > 0 &&
      !isCustomUrl.value &&
      (!saved || (isSavedLoopback && !savedStillLive))
    ) {
      selectedProxyUrl.value = env.ports[0].url;
    }
    // 如果账号当前没有绑定节点，优先尝试填入活跃节点或首选节点
    if (!selectedNode.value) {
      if (env.active_node) {
        selectedNode.value = env.active_node;
      } else if (env.nodes.length > 0) {
        selectedNode.value = env.nodes[0].name;
      }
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
    list = list.filter((n) => n.region === activeRegionTab.value);
  }

  if (searchKeyword.value.trim()) {
    const kw = searchKeyword.value.trim().toLowerCase();
    list = list.filter((n) => n.name.toLowerCase().includes(kw));
  }

  return list;
});

function handleSelectNode(nodeName: string) {
  if (props.account.node_locked && props.account.proxy_node && props.account.proxy_node !== nodeName) {
    if (!confirm(`当前账号已锁定节点「${props.account.proxy_node}」，确定要切换为「${nodeName}」吗？`)) {
      return;
    }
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
    const nodeVal = selectedNode.value.trim();
    const liveDefaultUrl = proxyEnv.value?.ports?.[0]?.url || '';
    const urlVal = selectedProxyUrl.value.trim() || liveDefaultUrl;
    const updated = await api.bindAccountProxyNode(
      props.account.id,
      urlVal,
      nodeVal,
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
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 12px;
  width: 100%;
  max-width: 640px;
  max-height: 90vh;
  display: flex;
  flex-direction: column;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.6);
}

.modal-header {
  padding: 14px 20px;
  border-bottom: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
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
  font-size: 1.05rem;
  font-weight: 700;
  color: #f8fafc;
  margin: 0;
}
.account-pill {
  font-size: 0.75rem;
  background: rgba(56, 189, 248, 0.12);
  color: #38bdf8;
  padding: 2px 8px;
  border-radius: 999px;
  font-family: ui-monospace, Consolas, Monaco, monospace;
}

.close-btn {
  background: none;
  border: none;
  color: #94a3b8;
  font-size: 1.3rem;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 6px;
  line-height: 1;
}
.close-btn:hover { background: rgba(255, 255, 255, 0.08); color: #fff; }

.modal-body {
  padding: 16px 20px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 14px;
  scrollbar-width: thin;
  scrollbar-color: rgba(148, 163, 184, 0.25) transparent;
}

.modal-body::-webkit-scrollbar {
  width: 6px;
}
.modal-body::-webkit-scrollbar-track {
  background: transparent;
}
.modal-body::-webkit-scrollbar-thumb {
  background: rgba(148, 163, 184, 0.25);
  border-radius: 9999px;
}
.modal-body::-webkit-scrollbar-thumb:hover {
  background: rgba(148, 163, 184, 0.45);
}

.client-status-card {
  display: flex;
  align-items: center;
  gap: 12px;
  background: rgba(15, 23, 42, 0.6);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 8px;
  padding: 10px 14px;
}
.client-status-card.online {
  border-color: rgba(16, 185, 129, 0.4);
  background: rgba(16, 185, 129, 0.06);
}
.status-icon { font-size: 1.4rem; }
.status-info { flex: 1; }
.status-title { font-weight: 600; font-size: 0.85rem; color: #f1f5f9; }
.status-desc { font-size: 0.72rem; color: #94a3b8; margin-top: 2px; }

.btn-refresh {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  color: #cbd5e1;
  padding: 4px 10px;
  border-radius: 6px;
  font-size: 0.75rem;
  cursor: pointer;
}
.btn-refresh:hover { background: rgba(255, 255, 255, 0.12); color: #fff; }

.detected-clients-bar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding: 8px 12px;
  background: rgba(15, 23, 42, 0.45);
  border: 1px solid rgba(51, 65, 85, 0.5);
  border-radius: 8px;
}
.detected-label {
  font-size: 0.72rem;
  color: #94a3b8;
  font-weight: 500;
  white-space: nowrap;
}
.detected-chips {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}
.detected-chip {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  background: rgba(30, 41, 59, 0.7);
  border: 1px solid rgba(71, 85, 105, 0.5);
  border-radius: 6px;
  padding: 3px 8px;
  font-size: 0.73rem;
  color: #e2e8f0;
}
.detected-chip.running {
  background: rgba(16, 185, 129, 0.12);
  border-color: rgba(16, 185, 129, 0.4);
  color: #6ee7b7;
}
.detected-chip.installed {
  background: rgba(56, 189, 248, 0.08);
  border-color: rgba(56, 189, 248, 0.3);
  color: #7dd3fc;
}
.detected-chip.pac {
  background: rgba(168, 85, 247, 0.1);
  border-color: rgba(168, 85, 247, 0.35);
  color: #d8b4fe;
}
.chip-status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #94a3b8;
}
.detected-chip.running .chip-status-dot {
  background: #10b981;
  box-shadow: 0 0 6px rgba(16, 185, 129, 0.8);
}
.detected-chip.installed .chip-status-dot {
  background: #38bdf8;
}
.chip-status-dot.pac-dot {
  background: #a855f7;
}
.chip-name {
  font-weight: 500;
}
.chip-badge {
  font-size: 0.65rem;
  padding: 1px 4px;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.08);
  color: inherit;
  opacity: 0.85;
}

.lock-notice-box {
  background: rgba(244, 63, 94, 0.1);
  border: 1px solid rgba(244, 63, 94, 0.3);
  border-radius: 8px;
  padding: 10px 14px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.lock-notice-content {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 0.8rem;
  color: #fecdd3;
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
  gap: 7px;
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
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  color: #cbd5e1;
  border-radius: 6px;
  padding: 5px 10px;
  font-size: 0.76rem;
  cursor: pointer;
  transition: all 0.15s ease;
}
.port-chip:hover {
  border-color: #38bdf8;
  color: #38bdf8;
}
.port-chip.active {
  background: rgba(56, 189, 248, 0.15);
  border-color: #38bdf8;
  color: #38bdf8;
  font-weight: 600;
}
.custom-port-input {
  background: #0f172a;
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 6px;
  padding: 7px 10px;
  color: #f8fafc;
  font-size: 0.82rem;
}

.section-header-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.node-bound-tag {
  font-size: 0.74rem;
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.12);
  border: 1px solid rgba(56, 189, 248, 0.3);
  padding: 2px 8px;
  border-radius: 4px;
  max-width: 280px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.node-input-row {
  display: flex;
  gap: 8px;
  align-items: center;
}

.custom-node-input {
  flex: 1;
  background: rgba(15, 23, 42, 0.85);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.7));
  border-radius: 6px;
  padding: 7px 11px;
  font-size: 0.82rem;
  color: #f8fafc;
  outline: none;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}
.custom-node-input:focus {
  border-color: #38bdf8;
  box-shadow: 0 0 0 2px rgba(56, 189, 248, 0.2);
}

.btn-clear-node {
  background: rgba(244, 63, 94, 0.12);
  border: 1px solid rgba(244, 63, 94, 0.3);
  color: #fb7185;
  padding: 6px 12px;
  border-radius: 6px;
  font-size: 0.76rem;
  cursor: pointer;
  white-space: nowrap;
  transition: all 0.15s ease;
}
.btn-clear-node:hover {
  background: #f43f5e;
  color: #fff;
}

.node-search-input {
  background: #0f172a;
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 6px;
  padding: 4px 8px;
  font-size: 0.76rem;
  color: #f8fafc;
  width: 150px;
}
.node-search-input:focus {
  border-color: #38bdf8;
  outline: none;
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
  font-size: 0.74rem;
  padding: 4px 8px;
  border-radius: 6px;
  cursor: pointer;
  white-space: nowrap;
  transition: all 0.15s ease;
}
.region-tab.active {
  background: rgba(255, 255, 255, 0.08);
  color: #38bdf8;
  font-weight: 600;
}
.tab-count {
  font-size: 0.65rem;
  opacity: 0.75;
  margin-left: 2px;
}

.node-list-box {
  max-height: 190px;
  overflow-y: auto;
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 8px;
  background: #0f172a;
}
.node-list-box::-webkit-scrollbar {
  width: 5px;
}
.node-list-box::-webkit-scrollbar-thumb {
  background: rgba(148, 163, 184, 0.25);
  border-radius: 3px;
}

.node-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 10px;
  border-bottom: 1px solid rgba(51, 65, 85, 0.4);
  cursor: pointer;
  font-size: 0.78rem;
  transition: background 0.12s ease;
}
.node-item:hover { background: rgba(56, 189, 248, 0.06); }
.node-item.selected {
  background: rgba(56, 189, 248, 0.14);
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
  font-size: 0.66rem;
  color: #64748b;
  text-transform: uppercase;
}
.node-delay {
  font-size: 0.7rem;
  padding: 1px 4px;
  border-radius: 4px;
}
.node-delay.fast { color: #34d399; }
.node-delay.medium { color: #fbbf24; }
.node-delay.slow { color: #f43f5e; }

.no-nodes-hint {
  padding: 24px;
  text-align: center;
  font-size: 0.76rem;
  color: #64748b;
}

.lock-toggle-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
  background: rgba(255, 255, 255, 0.02);
  padding: 8px 12px;
  border-radius: 8px;
  border: 1px dashed var(--border-color, rgba(51, 65, 85, 0.6));
}
.checkbox-label {
  display: flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
}
.checkbox-title { font-weight: 600; font-size: 0.8rem; color: #e2e8f0; }
.toggle-desc { font-size: 0.7rem; color: #94a3b8; }

.modal-footer {
  padding: 12px 20px;
  border-top: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.btn-cancel {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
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
  transition: all 0.15s ease;
}
.btn-save:hover:not(:disabled) {
  background: rgba(56, 189, 248, 0.25);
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
  transition: background 0.15s ease;
}
.btn-save-launch:hover:not(:disabled) { background: #0369a1; }
.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }
</style>
