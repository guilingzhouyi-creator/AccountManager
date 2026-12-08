<template>
  <div class="account-table-wrapper">
    <table class="account-table">
      <thead>
        <tr>
          <th style="width: 52px; text-align: center;" class="th-select-cell">
            <div class="th-select-box">
              <input
                type="checkbox"
                :checked="isAllSelected"
                :indeterminate="isIndeterminate"
                @change="handleHeaderSelectAll"
                title="全选/取消全选当前列表"
              />
              <button
                type="button"
                class="btn-th-invert"
                @click.stop="handleHeaderInvert"
                title="反选当前列表 (Ctrl+I)"
              >
                ⇄
              </button>
            </div>
          </th>
          <th
            style="width: 44px;"
            class="sortable-th"
            :class="{ active: isHeaderActive('time') }"
            @click="handleToggleHeaderSort('time')"
            title="点击切换录入时间排序"
          >
            # <span class="sort-indicator">{{ getSortIndicator('time') }}</span>
          </th>
          <th style="width: 72px;">类别</th>
          <th
            style="width: 140px;"
            class="sortable-th"
            :class="{ active: isHeaderActive('group') }"
            @click="handleToggleHeaderSort('group')"
            title="点击切换分组邻近聚类排序"
          >
            分组 <span class="sort-indicator">{{ getSortIndicator('group') }}</span>
          </th>
          <th
            class="sortable-th"
            :class="{ active: isHeaderActive('name') }"
            @click="handleToggleHeaderSort('name')"
            title="点击切换账号名称序号/字母排序"
          >
            账号 / 邮箱 <span class="sort-indicator">{{ getSortIndicator('name') }}</span>
          </th>
          <th style="width: 160px;">登录密码</th>
          <th style="width: 170px;">2FA 实时动态码</th>
          <th style="width: 170px;">辅助邮箱</th>
          <th style="width: 160px;">备注</th>
          <th style="width: 170px;">代理节点</th>
          <th
            style="width: 120px;"
            class="sortable-th"
            :class="{ active: isHeaderActive('status') }"
            @click="handleToggleHeaderSort('status')"
            title="点击切换按使用状态排序"
          >
            使用状态 <span class="sort-indicator">{{ getSortIndicator('status') }}</span>
          </th>
          <th style="width: 140px; text-align: right;">操作</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="(acc, index) in accounts"
          :key="acc.id"
          :class="[
            acc.account_type.toLowerCase(),
            {
              'is-deactivated': !!acc.deactivated_date,
              'is-selected': selectedIds?.has(acc.id)
            }
          ]"
        >
          <!-- 批量选择复选框 (支持 Shift 连续多选) -->
          <td
            class="col-select"
            style="text-align: center;"
            @mousedown="handleSelectMouseDown($event)"
            @click="handleSelectCellClick(acc, index, $event)"
          >
            <input
              type="checkbox"
              :checked="selectedIds?.has(acc.id) || false"
              @mousedown="handleSelectMouseDown($event)"
              @click.stop="handleCheckboxClick(index, $event)"
              @change.stop="$emit('toggle-select', acc.id)"
            />
          </td>

          <!-- 序号 (支持点击或 Shift 连续多选) -->
          <td
            class="col-index mono clickable"
            title="点击选择/反选该行 (按住 Shift 连续多选)"
            @mousedown="handleSelectMouseDown($event)"
            @click="handleSelectCellClick(acc, index, $event)"
          >
            {{ index + 1 }}
          </td>

          <!-- 平台 -->
          <td>
            <span class="type-pill generic">账号</span>
          </td>

          <!-- 分组 (纯净深色浮动组件，绝无原生白框与弹窗) -->
          <td>
            <AccountGroupSelect
              :current-group="acc.group"
              :existing-groups="existingGroups"
              @change="$emit('quick-update-group', acc.id, $event)"
              @open-manager="$emit('open-group-manager')"
            />
          </td>

          <!-- 账号邮箱 -->
          <td class="col-email">
            <div class="email-row">
              <div class="name-oauth-row">
                <span class="account-name" :title="acc.account_name">{{ acc.account_name }}</span>
                <button
                  type="button"
                  class="tbl-oauth-pill"
                  :class="{ 'is-authed': acc.oauth_authorized }"
                  @click.stop="$emit('toggle-oauth', acc)"
                  :title="acc.oauth_authorized
                    ? '已完成 Agy OAuth 认证 (点击切换状态)'
                    : '尚未完成 Agy OAuth 认证 (点击标记已完成)'"
                >
                  <span v-if="acc.oauth_authorized">🛡️ OAuth</span>
                  <span v-else>⚪ 待认证</span>
                </button>
              </div>
              <div class="email-details" @click="copyText(acc.account_email, '账号')">
                <span class="mono">{{
                  revealedEmails[acc.id]
                    ? acc.account_email
                    : maskEmail(acc.account_email)
                }}</span>
                <button
                  type="button"
                  class="mini-link"
                  @click.stop="toggleEmail(acc.id)"
                  title="切换显示明文"
                >
                  {{ revealedEmails[acc.id] ? '脱敏' : '明文' }}
                </button>
              </div>
            </div>
          </td>

          <!-- 密码 -->
          <td class="col-pwd">
            <div class="pwd-row mono">
              <span>{{ revealedPwds[acc.id] ? acc.password : maskPassword(acc.password) }}</span>
              <div class="btn-group-mini">
                <button class="mini-link" @click="togglePwd(acc.id)">
                  {{ revealedPwds[acc.id] ? '隐藏' : '显示' }}
                </button>
                <button class="mini-link" @click="copyText(acc.password, '密码')">复制</button>
              </div>
            </div>
          </td>

          <!-- 2FA 动态码 -->
          <td class="col-totp">
            <div v-if="acc.two_factor_secret" class="totp-badge-table" @click="copyTotp(acc)">
              <span class="totp-code mono">{{ formatTotp(totpMap[acc.id]?.code) }}</span>
              <span
                class="totp-rem"
                :class="{ danger: remainingSec <= 5 }"
              >{{ remainingSec }}s</span>
            </div>
            <span v-else class="text-empty">-</span>
          </td>

          <!-- 辅助邮箱 -->
          <td class="col-recovery">
            <span
              v-if="acc.recovery_email"
              class="mono clickable recovery-text"
              @click="copyText(acc.recovery_email, '辅助邮箱')"
              :title="`${acc.recovery_email}\n(点击复制)`"
            >
              {{ acc.recovery_email }}
            </span>
            <span v-else class="text-empty">-</span>
          </td>

          <!-- 备注 -->
          <td class="col-notes">
            <span
              v-if="acc.notes"
              class="notes-text clickable"
              @click="copyText(acc.notes, '备注')"
              @dblclick.stop="$emit('edit', acc)"
              :title="`${acc.notes}\n(单击复制，双击编辑)`"
            >
              {{ acc.notes }}
            </span>
            <span
              v-else
              class="text-empty clickable"
              @dblclick.stop="$emit('edit', acc)"
              title="双击添加备注"
            >
              -
            </span>
          </td>

          <!-- 代理节点与锁定 -->
          <td>
            <button
              type="button"
              class="proxy-badge"
              :class="{ locked: acc.node_locked, unconfigured: !acc.proxy_node }"
              @click="$emit('open-proxy', acc)"
              title="点击配置/切换代理"
            >
              <span v-if="acc.proxy_node">
                {{ acc.node_locked ? '🔒' : '🌐' }} {{ acc.proxy_node }}
              </span>
              <span v-else>未配置</span>
            </button>
          </td>

          <!-- 状态/使用时长 -->
          <td>
            <span class="usage-tag" :class="getUsage(acc).color">
              {{ getUsage(acc).status_label }}
            </span>
          </td>

          <!-- 操作 -->
          <td class="col-actions">
            <button
              class="btn-tbl-launch"
              @click="launchBrowser(acc)"
              title="启动独立指纹浏览器"
            >
              🚀
            </button>
            <button class="btn-tbl-icon" @click="$emit('edit', acc)" title="编辑">✏️</button>
            <button
              class="btn-tbl-icon danger"
              @click="$emit('delete', acc.id)"
              title="删除"
            >🗑️</button>
          </td>
        </tr>
      </tbody>
    </table>

    <transition name="fade">
      <div
        v-if="toastMessage"
        class="toast-floating"
        :class="{ 'toast-above-batch': hasSelection }"
      >
        {{ toastMessage }}
      </div>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, watch, onMounted, onUnmounted } from 'vue';
import type { GoogleAccount, TotpResult, SortMode } from '../types';
import { api } from '../api';
import { maskEmail, maskPassword } from '../utils/mask';
import { computeUsageInfo } from '../utils/parser';
import { computeRangeSelection } from '../utils/selection';
import { copyToClipboard, copySensitiveToClipboard } from '../utils/clipboard';
import AccountGroupSelect from './AccountGroupSelect.vue';

const props = defineProps<{
  accounts: GoogleAccount[];
  selectedIds?: Set<string>;
  existingGroups?: string[];
  sortMode?: SortMode;
  countdown?: number;
  selectionEpoch?: number;
}>();

const emit = defineEmits<{
  (e: 'edit', account: GoogleAccount): void;
  (e: 'delete', id: string): void;
  (e: 'open-proxy', account: GoogleAccount): void;
  (e: 'filter-group', group: string): void;
  (e: 'toggle-select', id: string): void;
  (e: 'toggle-select-all'): void;
  (e: 'invert-select'): void;
  (e: 'select-range', rangeIds: string[], willSelect: boolean): void;
  (e: 'toggle-oauth', account: GoogleAccount): void;
  (e: 'quick-update-group', accountId: string, newGroup: string): void;
  (e: 'open-group-manager'): void;
  (e: 'sort-change', mode: SortMode): void;
  (e: 'proxy-rebound', accountId: string, proxyUrl: string, proxyNode: string): void;
}>();

const lastClickedIndex = ref<number | null>(null);
const hasSelection = computed(() => (props.selectedIds?.size ?? 0) > 0);

watch(
  () => props.accounts,
  () => {
    lastClickedIndex.value = null;
  }
);

watch(
  () => props.selectedIds?.size ?? 0,
  (size) => {
    if (size === 0) {
      lastClickedIndex.value = null;
    }
  }
);

watch(
  () => props.selectionEpoch,
  () => {
    lastClickedIndex.value = null;
  }
);

function handleHeaderSelectAll() {
  lastClickedIndex.value = null;
  emit('toggle-select-all');
}

function handleHeaderInvert() {
  lastClickedIndex.value = null;
  emit('invert-select');
}

function handleSelectMouseDown(event: MouseEvent) {
  if (event.shiftKey) {
    event.preventDefault();
  }
}

function handleRangeSelect(currentIndex: number) {
  const allIds = props.accounts.map((a) => a.id);
  const anchorIndex = lastClickedIndex.value;
  const { rangeIds, newLastIndex } = computeRangeSelection(
    allIds,
    anchorIndex,
    currentIndex
  );

  let willSelect = true;
  if (
    anchorIndex !== null &&
    anchorIndex >= 0 &&
    anchorIndex < props.accounts.length
  ) {
    const anchorId = props.accounts[anchorIndex].id;
    willSelect = props.selectedIds?.has(anchorId) ?? true;
  } else {
    const currId = props.accounts[currentIndex]?.id;
    willSelect = currId ? !props.selectedIds?.has(currId) : true;
  }

  lastClickedIndex.value = newLastIndex;
  emit('select-range', rangeIds, willSelect);
}

function handleCheckboxClick(
  index: number,
  event: MouseEvent
) {
  if (event.shiftKey) {
    event.preventDefault();
    if (typeof window !== 'undefined') {
      window.getSelection()?.removeAllRanges();
    }
    handleRangeSelect(index);
  } else {
    lastClickedIndex.value = index;
  }
}

function handleSelectCellClick(
  acc: GoogleAccount,
  index: number,
  event: MouseEvent
) {
  if (event.shiftKey) {
    if (typeof window !== 'undefined') {
      window.getSelection()?.removeAllRanges();
    }
    handleRangeSelect(index);
  } else {
    lastClickedIndex.value = index;
    emit('toggle-select', acc.id);
  }
}

function isHeaderActive(col: 'time' | 'group' | 'name' | 'status'): boolean {
  if (!props.sortMode) return false;
  if (col === 'group') return props.sortMode === 'group';
  if (col === 'name') return props.sortMode === 'name_asc' || props.sortMode === 'name_desc';
  if (col === 'time') return props.sortMode === 'time_asc' || props.sortMode === 'time_desc';
  if (col === 'status') return props.sortMode === 'status';
  return false;
}

function getSortIndicator(col: 'time' | 'group' | 'name' | 'status'): string {
  if (!props.sortMode) return '⇅';
  if (col === 'group') return props.sortMode === 'group' ? '▼' : '⇅';
  if (col === 'status') return props.sortMode === 'status' ? '▼' : '⇅';
  if (col === 'name') {
    if (props.sortMode === 'name_asc') return '▲';
    if (props.sortMode === 'name_desc') return '▼';
    return '⇅';
  }
  if (col === 'time') {
    if (props.sortMode === 'time_asc') return '▲';
    if (props.sortMode === 'time_desc') return '▼';
    return '⇅';
  }
  return '⇅';
}

function handleToggleHeaderSort(col: 'time' | 'group' | 'name' | 'status') {
  if (col === 'group') {
    emit('sort-change', props.sortMode === 'group' ? 'name_asc' : 'group');
  } else if (col === 'name') {
    emit('sort-change', props.sortMode === 'name_asc' ? 'name_desc' : 'name_asc');
  } else if (col === 'time') {
    emit('sort-change', props.sortMode === 'time_desc' ? 'time_asc' : 'time_desc');
  } else if (col === 'status') {
    emit('sort-change', props.sortMode === 'status' ? 'group' : 'status');
  }
}

const isAllSelected = computed(() => {
  if (!props.accounts.length || !props.selectedIds) return false;
  return props.accounts.every((a) => props.selectedIds?.has(a.id));
});

const isIndeterminate = computed(() => {
  if (!props.accounts.length || !props.selectedIds) return false;
  const count = props.accounts.filter((a) => props.selectedIds?.has(a.id)).length;
  return count > 0 && count < props.accounts.length;
});

const revealedEmails = reactive<Record<string, boolean>>({});
const revealedPwds = reactive<Record<string, boolean>>({});
const totpMap = reactive<Record<string, TotpResult>>({});
const loadedSecrets: Record<string, string> = {};
const remainingSec = ref(props.countdown ?? 30);
const toastMessage = ref('');
let timerId: number | null = null;
let toastTimer: number | null = null;

function toggleEmail(id: string) {
  revealedEmails[id] = !revealedEmails[id];
}

function togglePwd(id: string) {
  revealedPwds[id] = !revealedPwds[id];
}

function getUsage(acc: GoogleAccount) {
  return computeUsageInfo(acc.purchase_date, acc.deactivated_date);
}

function formatTotp(code?: string) {
  if (!code || code === '------') return '------';
  if (code.length === 6) return `${code.slice(0, 3)} ${code.slice(3)}`;
  return code;
}

async function refreshAllTotp(force = false) {
  const now = Math.floor(Date.now() / 1000);
  if (props.countdown === undefined) {
    remainingSec.value = 30 - (now % 30);
  }

  const targets: GoogleAccount[] = [];
  for (const acc of props.accounts) {
    const secret = acc.two_factor_secret || '';
    if (!secret) {
      delete totpMap[acc.id];
      delete loadedSecrets[acc.id];
      continue;
    }
    if (force || loadedSecrets[acc.id] !== secret || !totpMap[acc.id]) {
      targets.push(acc);
    }
  }

  if (targets.length === 0) return;

  await Promise.all(
    targets.map(async (acc) => {
      const secretSnapshot = acc.two_factor_secret;
      try {
        const res = await api.getTotp(secretSnapshot);
        const latest = props.accounts.find((a) => a.id === acc.id);
        if (!latest || latest.two_factor_secret !== secretSnapshot) return;
        totpMap[acc.id] = res;
        loadedSecrets[acc.id] = secretSnapshot;
      } catch {
        const latest = props.accounts.find((a) => a.id === acc.id);
        if (!latest || latest.two_factor_secret !== secretSnapshot) return;
        totpMap[acc.id] = { code: '------', remaining_seconds: 30, period: 30 };
        delete loadedSecrets[acc.id];
      }
    })
  );
}

watch(
  () => props.countdown,
  (val) => {
    if (val === undefined) return;
    remainingSec.value = val;
    if (val === 30) {
      refreshAllTotp(true);
    }
  },
  { immediate: true }
);

watch(
  () => props.accounts.map((a) => `${a.id}:${a.two_factor_secret || ''}`).join('|'),
  () => {
    refreshAllTotp(false);
  }
);

function copyTotp(acc: GoogleAccount) {
  const t = totpMap[acc.id]?.code;
  if (t && t !== '------') {
    copyText(t, '2FA 验证码');
  }
}

async function launchBrowser(acc: GoogleAccount) {
  try {
    const res = await api.launchBrowser(acc);
    if (res.ok) {
      if (res.proxy_rebound) {
        emit(
          'proxy-rebound',
          acc.id,
          res.effective_proxy_url || '',
          res.effective_proxy_node || ''
        );
      }
      if (res.warning) {
        showToast(res.warning);
      } else {
        showToast(`🚀 浏览器已启动 (${res.profile_code})`);
      }
    } else {
      showToast(`❌ 启动失败: ${res.error}`);
    }
  } catch (err: unknown) {
    showToast(`❌ 启动异常: ${err instanceof Error ? err.message : String(err)}`);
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
  }, 1600);
}

onMounted(() => {
  refreshAllTotp(true);
  if (props.countdown === undefined) {
    timerId = window.setInterval(() => {
      const now = Math.floor(Date.now() / 1000);
      const rem = 30 - (now % 30);
      remainingSec.value = rem;
      if (rem === 30) {
        refreshAllTotp(true);
      }
    }, 1000);
  }
});

onUnmounted(() => {
  if (timerId !== null) clearInterval(timerId);
  if (toastTimer !== null) clearTimeout(toastTimer);
});
</script>

<style scoped>
.account-table-wrapper {
  position: relative;
  width: 100%;
  overflow-x: auto;
  background: var(--bg-card, #1e293b);
  border: 1px solid var(--border-color, #334155);
  border-radius: 12px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
}

.account-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.82rem;
  text-align: left;
}

thead {
  background: rgba(15, 23, 42, 0.7);
  border-bottom: 2px solid var(--border-color, #334155);
}

th {
  padding: 10px 12px;
  color: #94a3b8;
  font-weight: 600;
  font-size: 0.76rem;
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

.th-select-cell {
  padding: 8px 4px !important;
  user-select: none;
}

.th-select-box {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
}

.btn-th-invert {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  padding: 0;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid rgba(255, 255, 255, 0.15);
  border-radius: 3px;
  color: #94a3b8;
  font-size: 11px;
  line-height: 1;
  cursor: pointer;
  transition: all 0.15s ease;
}

.btn-th-invert:hover {
  background: rgba(56, 189, 248, 0.2);
  border-color: rgba(56, 189, 248, 0.5);
  color: #38bdf8;
  transform: scale(1.08);
}

th.sortable-th {
  cursor: pointer;
  user-select: none;
  transition: color 0.15s ease, background 0.15s ease;
}

th.sortable-th:hover {
  color: #38bdf8;
  background: rgba(56, 189, 248, 0.08);
}

th.sortable-th.active {
  color: #38bdf8;
}

.sort-indicator {
  font-size: 0.72rem;
  margin-left: 2px;
  opacity: 0.75;
}

th.sortable-th.active .sort-indicator {
  opacity: 1;
  font-weight: bold;
}

tbody tr {
  border-bottom: 1px solid rgba(51, 65, 85, 0.5);
  transition: background 0.15s;
}
tbody tr:hover {
  background: rgba(56, 189, 248, 0.05);
}
tbody tr.is-deactivated {
  opacity: 0.7;
}

tbody tr.is-selected {
  background: rgba(56, 189, 248, 0.12) !important;
}

td {
  padding: 9px 12px;
  color: #e2e8f0;
  vertical-align: middle;
}

.col-select {
  cursor: pointer;
  user-select: none;
}

.col-index { color: #64748b; font-size: 0.75rem; }
.col-index.clickable {
  cursor: pointer;
  user-select: none;
  transition: color 0.15s ease;
}
.col-index.clickable:hover {
  color: #38bdf8;
}

.type-pill {
  font-size: 0.68rem;
  padding: 2px 6px;
  border-radius: 4px;
  font-weight: 600;
}
.type-pill.google { background: rgba(59, 130, 246, 0.2); color: #60a5fa; }
.type-pill.chatgpt { background: rgba(16, 185, 129, 0.2); color: #34d399; }
.type-pill.other { background: rgba(148, 163, 184, 0.2); color: #94a3b8; }

.text-muted {
  color: #475569;
  font-size: 0.8rem;
}

.email-row {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.name-oauth-row {
  display: flex;
  align-items: center;
  gap: 6px;
}
.tbl-oauth-pill {
  background: rgba(245, 158, 11, 0.12);
  color: #fbbf24;
  border: 1px solid rgba(245, 158, 11, 0.35);
  border-radius: 4px;
  padding: 1px 6px;
  font-size: 0.68rem;
  font-weight: 500;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  transition: all 0.15s ease;
  line-height: 1.2;
}
.tbl-oauth-pill:hover {
  filter: brightness(1.2);
  border-color: #fbbf24;
}
.tbl-oauth-pill.is-authed {
  background: rgba(16, 185, 129, 0.14);
  color: #34d399;
  border-color: rgba(16, 185, 129, 0.4);
  font-weight: 600;
}
.tbl-oauth-pill.is-authed:hover {
  border-color: #34d399;
}
.account-name {
  font-weight: 600;
  font-size: 0.82rem;
  color: #f8fafc;
}
.email-details {
  display: flex;
  align-items: center;
  gap: 6px;
  color: #94a3b8;
  font-size: 0.78rem;
  cursor: pointer;
}
.email-details:hover { color: #38bdf8; }

.pwd-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 0.78rem;
}

.btn-group-mini {
  display: flex;
  gap: 4px;
}
.mini-link {
  background: none;
  border: none;
  color: #38bdf8;
  font-size: 0.7rem;
  cursor: pointer;
  padding: 0;
}
.mini-link:hover { text-decoration: underline; }

.totp-badge-table {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  background: rgba(16, 185, 129, 0.15);
  border: 1px solid rgba(16, 185, 129, 0.3);
  padding: 3px 8px;
  border-radius: 6px;
  cursor: pointer;
}
.totp-badge-table:hover { background: rgba(16, 185, 129, 0.25); }
.totp-code { font-weight: 700; color: #34d399; font-size: 0.85rem; }
.totp-rem { font-size: 0.7rem; color: #a7f3d0; }
.totp-rem.danger { color: #f43f5e; font-weight: bold; }

.col-recovery {
  max-width: 170px;
}
.recovery-text {
  display: inline-block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.col-notes {
  max-width: 160px;
}
.notes-text {
  display: inline-block;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.78rem;
  color: #cbd5e1;
  transition: color 0.15s ease;
}
.notes-text:hover {
  color: #38bdf8;
}

.proxy-badge {
  background: rgba(56, 189, 248, 0.1);
  color: #38bdf8;
  border: 1px solid rgba(56, 189, 248, 0.3);
  border-radius: 6px;
  padding: 3px 6px;
  font-size: 0.72rem;
  cursor: pointer;
  max-width: 150px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.proxy-badge.locked {
  background: rgba(16, 185, 129, 0.12);
  color: #34d399;
  border-color: rgba(16, 185, 129, 0.35);
}
.proxy-badge.unconfigured {
  background: rgba(255, 255, 255, 0.04);
  color: #64748b;
  border-color: #334155;
}

.usage-tag {
  font-size: 0.7rem;
  padding: 2px 6px;
  border-radius: 999px;
  font-weight: 600;
}
.usage-tag.green { background: rgba(16, 185, 129, 0.15); color: #34d399; }
.usage-tag.gray { background: rgba(148, 163, 184, 0.15); color: #94a3b8; }
.usage-tag.red { background: rgba(244, 63, 94, 0.15); color: #fb7185; }

.col-actions {
  text-align: right;
  white-space: nowrap;
}

.btn-tbl-launch {
  background: #0284c7;
  color: #fff;
  border: none;
  border-radius: 5px;
  padding: 3px 6px;
  font-size: 0.82rem;
  cursor: pointer;
  margin-right: 4px;
}
.btn-tbl-launch:hover { background: #0369a1; }

.btn-tbl-icon {
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-color, #334155);
  border-radius: 5px;
  padding: 3px 5px;
  font-size: 0.78rem;
  cursor: pointer;
  margin-left: 2px;
}
.btn-tbl-icon:hover { background: rgba(255, 255, 255, 0.12); }
.btn-tbl-icon.danger:hover { background: rgba(244, 63, 94, 0.2); }

.clickable { cursor: pointer; }
.clickable:hover { color: #38bdf8; }
.text-empty { color: #475569; }
.mono { font-family: ui-monospace, Consolas, Monaco, monospace; }

.toast-floating {
  position: fixed;
  bottom: 24px;
  left: 50%;
  transform: translateX(-50%);
  background: rgba(15, 23, 42, 0.95);
  border: 1px solid #38bdf8;
  color: #fff;
  padding: 6px 14px;
  border-radius: 8px;
  font-size: 0.82rem;
  z-index: 2500;
  pointer-events: none;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
  transition: bottom 0.2s ease;
}

.toast-floating.toast-above-batch {
  bottom: 96px;
}
</style>
