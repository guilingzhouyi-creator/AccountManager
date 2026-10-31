<template>
  <div class="account-table-wrapper">
    <table class="account-table">
      <thead>
        <tr>
          <th style="width: 48px;">#</th>
          <th style="width: 100px;">平台</th>
          <th>账号 / 邮箱</th>
          <th style="width: 160px;">登录密码</th>
          <th style="width: 170px;">2FA 实时动态码</th>
          <th>辅助邮箱</th>
          <th style="width: 170px;">代理节点</th>
          <th style="width: 130px;">使用状态</th>
          <th style="width: 140px; text-align: right;">操作</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="(acc, index) in accounts"
          :key="acc.id"
          :class="[acc.account_type.toLowerCase(), { 'is-deactivated': !!acc.deactivated_date }]"
        >
          <!-- 序号 -->
          <td class="col-index mono">{{ index + 1 }}</td>

          <!-- 平台 -->
          <td>
            <span class="type-pill" :class="acc.account_type.toLowerCase()">
              {{ acc.account_type }}
            </span>
          </td>

          <!-- 账号邮箱 -->
          <td class="col-email">
            <div class="email-row">
              <span class="account-name" :title="acc.account_name">{{ acc.account_name }}</span>
              <div class="email-details" @click="copyText(acc.account_email, '账号')">
                <span class="mono">{{ revealedEmails[acc.id] ? acc.account_email : maskEmail(acc.account_email) }}</span>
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
              <span class="totp-rem" :class="{ danger: remainingSec <= 5 }">{{ remainingSec }}s</span>
            </div>
            <span v-else class="text-empty">-</span>
          </td>

          <!-- 辅助邮箱 -->
          <td class="col-recovery">
            <span
              v-if="acc.recovery_email"
              class="mono clickable"
              @click="copyText(acc.recovery_email, '辅助邮箱')"
              title="点击复制"
            >
              {{ acc.recovery_email }}
            </span>
            <span v-else class="text-empty">-</span>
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
            <button class="btn-tbl-icon danger" @click="$emit('delete', acc.id)" title="删除">🗑️</button>
          </td>
        </tr>
      </tbody>
    </table>

    <transition name="fade">
      <div v-if="toastMessage" class="toast-floating">
        {{ toastMessage }}
      </div>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, onMounted, onUnmounted } from 'vue';
import type { GoogleAccount, TotpResult } from '../types';
import { api } from '../api';
import { maskEmail, maskPassword } from '../utils/mask';
import { computeUsageInfo } from '../utils/parser';

const props = defineProps<{
  accounts: GoogleAccount[];
}>();

defineEmits<{
  (e: 'edit', account: GoogleAccount): void;
  (e: 'delete', id: string): void;
  (e: 'open-proxy', account: GoogleAccount): void;
}>();

const revealedEmails = reactive<Record<string, boolean>>({});
const revealedPwds = reactive<Record<string, boolean>>({});
const totpMap = reactive<Record<string, TotpResult>>({});
const remainingSec = ref(30);
const toastMessage = ref('');
let timerId: number | null = null;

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

async function refreshAllTotp() {
  const now = Math.floor(Date.now() / 1000);
  remainingSec.value = 30 - (now % 30);

  for (const acc of props.accounts) {
    if (!acc.two_factor_secret) continue;
    try {
      const res = await api.getTotp(acc.two_factor_secret);
      totpMap[acc.id] = res;
    } catch {
      totpMap[acc.id] = { code: '------', remaining_seconds: 30, period: 30 };
    }
  }
}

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
      showToast(`🚀 浏览器已启动 (${res.profile_code})`);
    } else {
      showToast(`❌ 启动失败: ${res.error}`);
    }
  } catch (err: unknown) {
    showToast(`❌ 启动异常: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function copyText(text: string, label: string) {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    showToast(`已复制 ${label}`);
  } catch {
    showToast(`复制失败`);
  }
}

function showToast(msg: string) {
  toastMessage.value = msg;
  setTimeout(() => {
    if (toastMessage.value === msg) {
      toastMessage.value = '';
    }
  }, 1600);
}

onMounted(() => {
  refreshAllTotp();
  timerId = window.setInterval(() => {
    const now = Math.floor(Date.now() / 1000);
    const rem = 30 - (now % 30);
    remainingSec.value = rem;
    if (rem === 30) {
      refreshAllTotp();
    }
  }, 1000);
});

onUnmounted(() => {
  if (timerId !== null) clearInterval(timerId);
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

td {
  padding: 9px 12px;
  color: #e2e8f0;
  vertical-align: middle;
}

.col-index { color: #64748b; font-size: 0.75rem; }

.type-pill {
  font-size: 0.68rem;
  padding: 2px 6px;
  border-radius: 4px;
  font-weight: 600;
}
.type-pill.google { background: rgba(59, 130, 246, 0.2); color: #60a5fa; }
.type-pill.chatgpt { background: rgba(16, 185, 129, 0.2); color: #34d399; }
.type-pill.other { background: rgba(148, 163, 184, 0.2); color: #94a3b8; }

.email-row {
  display: flex;
  flex-direction: column;
  gap: 2px;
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
  z-index: 1000;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
}
</style>
