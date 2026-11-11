<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content">
      <div class="modal-header">
        <div class="modal-title-row">
          <h2>{{ isEdit ? '编辑账号信息' : '新增 / 智能导入账号' }}</h2>
          <div class="header-badges">
            <span class="type-pill" :class="form.account_type.toLowerCase()">{{ form.account_type }}</span>
          </div>
        </div>
        <button class="close-btn" @click="$emit('close')">×</button>
      </div>

      <!-- 智能快递式粘贴框 (新增模式下置顶，编辑模式下折叠) -->
      <div v-if="!isEdit" class="smart-paste-section">
        <div class="smart-header">
          <div class="smart-title">
            <span>⚡ 快递式智能粘贴解析</span>
            <span class="smart-tag">容错支持换行、空格、制表符、---- 任意分隔与 ChatGPT 块状格式</span>
          </div>
          <button v-if="smartRawText" type="button" class="clear-link" @click="smartRawText = ''">清空</button>
        </div>
        <textarea
          v-model="smartRawText"
          @input="handleSmartInput"
          rows="3"
          placeholder="在此直接粘贴账号文本（支持多行批量），例如:
user@gmail.com----pwd123----recovery@outlook.com----JBSWY3DPEHPK3PXP
或 ChatGPT 购买记录/账密格式"
          class="smart-textarea mono"
        ></textarea>

        <!-- 批量导入提示条 -->
        <div v-if="parsedBatch.length > 1" class="batch-banner">
          <div class="batch-info">
            <span class="batch-icon">📦</span>
            <div>
              <strong>成功识别到 {{ parsedBatch.length }} 个独立账号！</strong>
              <div class="batch-group-assign">
                <span class="batch-assign-label">统一指定分组:</span>
                <AccountGroupSelect
                  :current-group="batchGroup"
                  :existing-groups="existingGroups"
                  placeholder="未指定 (按各行原样)"
                  @change="handleBatchGroupChange"
                  @open-manager="$emit('open-group-manager')"
                />
                <span class="batch-alias-hint" v-if="batchGroup">
                  ⚡ 自动递增别名: {{ extractGroupPrefix(batchGroup) }}1,
                  {{ extractGroupPrefix(batchGroup) }}2...
                </span>
              </div>
              <div class="batch-preview-list">
                <span v-for="(item, idx) in parsedBatch.slice(0, 3)" :key="idx" class="batch-item-pill">
                  {{ item.account_email }}
                </span>
                <span v-if="parsedBatch.length > 3" class="batch-item-pill more">+ 剩余 {{ parsedBatch.length - 3 }} 个</span>
              </div>
            </div>
          </div>
          <button type="button" class="btn-batch-import" @click="handleBatchImport">
            一键全部导入 ({{ parsedBatch.length }})
          </button>
        </div>

        <div v-else-if="parsedBatch.length === 1" class="single-parsed-banner">
          <span>✅ 已智能解析出 1 个账号，下方表单已自动填好，可核对后保存</span>
        </div>
      </div>

      <form @submit.prevent="handleSave" class="modal-form">
        <!-- 账号类型 -->
        <div class="form-group">
          <label>平台生态类型</label>
          <div class="type-selector">
            <label class="radio-pill" :class="{ active: form.account_type === 'Google' }">
              <input type="radio" v-model="form.account_type" value="Google" />
              <span>🌐 Google 账号</span>
            </label>
            <label class="radio-pill" :class="{ active: form.account_type === 'ChatGPT' }">
              <input type="radio" v-model="form.account_type" value="ChatGPT" />
              <span>🤖 ChatGPT / OpenAI</span>
            </label>
            <label class="radio-pill" :class="{ active: form.account_type === 'Other' }">
              <input type="radio" v-model="form.account_type" value="Other" />
              <span>🔑 其他平台</span>
            </label>
          </div>
        </div>

        <!-- 邮箱与名称与自定义分组 -->
        <div class="form-row">
          <div class="form-group flex-2">
            <div class="label-header">
              <label>账号 / 邮箱 <span class="required">*</span></label>
            </div>
            <input
              type="text"
              v-model="form.account_email"
              placeholder="例如: example@gmail.com"
              required
              class="mono"
            />
          </div>
          <div class="form-group flex-1">
            <div class="label-header">
              <label>别名备注</label>
              <button
                type="button"
                class="text-btn auto-alias-btn"
                v-if="suggestedAlias"
                @click="form.account_name = suggestedAlias"
                title="依据当前分组自动递增编号填充别名"
              >
                ⚡ 递增编号: {{ suggestedAlias }}
              </button>
            </div>
            <input
              type="text"
              v-model="form.account_name"
              :placeholder="suggestedAlias ? `例如: ${suggestedAlias}` : '例如: Google1 / 主力号'"
            />
          </div>
          <div class="form-group flex-1">
            <div class="label-header">
              <label>所属分组</label>
            </div>
            <div class="account-modal-group-select">
              <AccountGroupSelect
                :current-group="form.group"
                :existing-groups="existingGroups"
                placeholder="+ 选择所属分组"
                @change="handleGroupChange"
                @open-manager="$emit('open-group-manager')"
              />
            </div>
          </div>
        </div>

        <!-- 密码与修改状态 -->
        <div class="form-group">
          <div class="label-header">
            <label>登录密码 <span class="required">*</span></label>
            <div class="label-right">
              <label class="checkbox-inline">
                <input type="checkbox" v-model="form.password_modified" />
                <span>密码已改</span>
              </label>
              <button type="button" class="text-btn" @click="generateStrongPassword">
                ⚡ 随机强密码
              </button>
            </div>
          </div>
          <div class="password-wrapper">
            <input
              :type="showPassword ? 'text' : 'password'"
              v-model="form.password"
              placeholder="请输入登录密码"
              required
              class="mono"
            />
            <button type="button" class="toggle-eye" @click="showPassword = !showPassword">
              {{ showPassword ? '隐藏' : '显示' }}
            </button>
          </div>
        </div>

        <!-- 2FA 密钥与初始密钥 -->
        <div class="form-row">
          <div class="form-group flex-1">
            <div class="label-header">
              <label>当前 2FA 密钥 (Authenticator Secret)</label>
              <div class="label-right">
                <label class="checkbox-inline">
                  <input type="checkbox" v-model="form.twofa_modified" />
                  <span>2FA已改</span>
                </label>
              </div>
            </div>
            <input
              type="text"
              v-model="form.two_factor_secret"
              @input="checkTotpPreview"
              placeholder="例如: JBSWY3DPEHPK3PXP (Base32)"
              class="mono"
            />
            <div v-if="totpPreview" class="totp-preview-badge">
              <span class="preview-icon">✓</span>
              <span>实时动态码: <strong class="mono">{{ totpPreview.code }}</strong> (剩余 {{ totpPreview.remaining_seconds }}s)</span>
            </div>
            <div v-else-if="totpError" class="totp-error-badge">
              <span>⚠️ {{ totpError }}</span>
            </div>
          </div>

          <div class="form-group flex-1">
            <div class="label-header">
              <label>初始 2FA 密钥备份 (原出厂秘钥)</label>
              <div class="label-right"></div>
            </div>
            <input
              type="text"
              v-model="form.initial_two_factor_secret"
              placeholder="改密前的原 2FA 密钥（便于回溯）"
              class="mono"
            />
          </div>
        </div>

        <!-- 辅助邮箱与手机 -->
        <div class="form-row">
          <div class="form-group flex-1">
            <div class="label-header">
              <label>辅助验证邮箱</label>
            </div>
            <input
              type="email"
              v-model="form.recovery_email"
              placeholder="例如: backup@outlook.com"
              class="mono"
            />
          </div>
          <div class="form-group flex-1">
            <div class="label-header">
              <label>辅助验证电话</label>
            </div>
            <input
              type="text"
              v-model="form.recovery_phone"
              placeholder="例如: +86 13800138000"
              class="mono"
            />
          </div>
        </div>

        <!-- 采购与停用日期 -->
        <div class="form-row">
          <div class="form-group flex-1">
            <div class="label-header">
              <label>起用 / 采购日期</label>
            </div>
            <input
              type="date"
              v-model="form.purchase_date"
              @click="openDatePicker"
            />
          </div>
          <div class="form-group flex-1">
            <div class="label-header">
              <label>停用日期 (选填/标记停用)</label>
            </div>
            <input
              type="date"
              v-model="form.deactivated_date"
              @click="openDatePicker"
            />
          </div>
        </div>

        <!-- 代理节点与锁定 -->
        <div class="form-row">
          <div class="form-group flex-1">
            <div class="label-header">
              <label>绑定代理服务器 (Proxy URL)</label>
            </div>
            <input
              type="text"
              v-model="form.proxy_url"
              placeholder="例如: http://127.0.0.1:7890"
              class="mono"
            />
          </div>
          <div class="form-group flex-1">
            <div class="label-header">
              <label>代理节点名 (Proxy Node)</label>
              <label class="checkbox-inline">
                <input type="checkbox" v-model="form.node_locked" />
                <span :class="{ 'locked-text': form.node_locked }">
                  {{ form.node_locked ? '🔒 强锁定' : '🔓 未锁定' }}
                </span>
              </label>
            </div>
            <input
              type="text"
              v-model="form.proxy_node"
              placeholder="输入本机客户端对应节点名称 (例如从代理探测中选择)"
            />
          </div>
        </div>

        <!-- Agy Studio OAuth 状态 -->
        <div class="form-row">
          <div class="form-group flex-1">
            <div class="label-header">
              <label>Agy Studio OAuth 认证状态</label>
              <label class="checkbox-inline">
                <input type="checkbox" v-model="form.oauth_authorized" />
                <span :class="{ 'authed-text': form.oauth_authorized }">
                  {{ form.oauth_authorized ? '🛡️ 已完成 OAuth 认证' : '⚪ 待认证' }}
                </span>
              </label>
            </div>
            <p class="field-hint">
              勾选标记该账号已在 Agy Studio 中完成第三方授权，主看板和 OAuth 弹窗将同步呈现对应状态。
            </p>
          </div>
        </div>

        <!-- 备注 -->
        <div class="form-group">
          <div class="label-header">
            <label>备注说明 (8位备用码、注册地区等)</label>
          </div>
          <textarea
            v-model="form.notes"
            rows="2"
            placeholder="例如: 备用验证码：12345678, 87654321..."
          ></textarea>
        </div>

        <div class="modal-actions">
          <button type="button" class="btn-secondary" @click="$emit('close')">取消</button>
          <button type="submit" class="btn-primary" :disabled="saving">
            {{ saving ? '保存中...' : (isEdit ? '保存更改' : '确认保存') }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, computed, onMounted } from 'vue';
import type { GoogleAccount, TotpResult } from '../types';
import { api } from '../api';
import { parseAccountText } from '../utils/parser';
import AccountGroupSelect from './AccountGroupSelect.vue';
import {
  normalizeGroupName,
  extractGroupPrefix,
  generateGroupAlias,
  getNextGroupIndex,
} from '../utils/group-helper';

const props = defineProps<{
  account?: GoogleAccount | null;
  existingGroups?: string[];
  accounts?: GoogleAccount[];
}>();

const emit = defineEmits<{
  (e: 'close'): void;
  (e: 'save', account: GoogleAccount): void;
  (e: 'batch-save', accounts: Partial<GoogleAccount>[]): void;
  (e: 'open-group-manager'): void;
}>();

const isEdit = computed(() => !!props.account);
const showPassword = ref(false);
const saving = ref(false);

const smartRawText = ref('');
const parsedBatch = ref<Partial<GoogleAccount>[]>([]);
const batchGroup = ref('');

const form = reactive<GoogleAccount>({
  id: '',
  account_type: 'Google',
  account_email: '',
  account_name: '',
  group: '',
  password: '',
  password_modified: false,
  recovery_email: '',
  recovery_phone: '',
  two_factor_secret: '',
  initial_two_factor_secret: '',
  twofa_modified: false,
  purchase_date: new Date().toISOString().slice(0, 10),
  deactivated_date: '',
  reg_year: '',
  reg_region: '',
  notes: '',
  fp_config_json: '',
  proxy_url: '',
  proxy_node: '',
  node_locked: false,
  oauth_authorized: false,
  oauth_authorized_at: 0,
  created_at: 0,
  updated_at: 0,
});

const totpPreview = ref<TotpResult | null>(null);
const totpError = ref<string | null>(null);

const suggestedAlias = computed(() => {
  const norm = normalizeGroupName(form.group);
  if (!norm) return '';
  const prefix = extractGroupPrefix(norm);
  const idx = getNextGroupIndex(props.accounts || [], norm);
  return generateGroupAlias(prefix, idx);
});

function handleGroupChange(newGroup: string) {
  const norm = normalizeGroupName(newGroup);
  const oldPrefix = form.group ? extractGroupPrefix(form.group) : '';
  form.group = norm;

  // 新增账号且别名为空或跟随旧前缀时，自动填充新分组递增别名
  if (!form.id) {
    if (!form.account_name) {
      if (norm) form.account_name = suggestedAlias.value;
    } else if (oldPrefix) {
      const oldRegex = new RegExp(`^${oldPrefix}\\d+$`, 'i');
      if (oldRegex.test(form.account_name)) {
        form.account_name = suggestedAlias.value;
      }
    }
  }
}

function handleBatchGroupChange(newGroup: string) {
  batchGroup.value = normalizeGroupName(newGroup);
}

function handleSmartInput() {
  const text = smartRawText.value.trim();
  if (!text) {
    parsedBatch.value = [];
    return;
  }

  const list = parseAccountText(text);
  parsedBatch.value = list;

  if (list.length === 1) {
    const item = list[0];
    if (item.account_type) form.account_type = item.account_type;
    if (item.account_email) form.account_email = item.account_email;
    if (item.account_name) form.account_name = item.account_name;
    if (item.group) handleGroupChange(item.group);
    if (item.password) form.password = item.password;
    if (item.recovery_email) form.recovery_email = item.recovery_email;
    if (item.recovery_phone) form.recovery_phone = item.recovery_phone;
    if (item.two_factor_secret) form.two_factor_secret = item.two_factor_secret;
    if (item.initial_two_factor_secret) form.initial_two_factor_secret = item.initial_two_factor_secret;
    if (item.purchase_date) form.purchase_date = item.purchase_date;
    if (item.deactivated_date) form.deactivated_date = item.deactivated_date;
    if (item.notes) form.notes = item.notes;
    checkTotpPreview();
  }
}

function handleBatchImport() {
  if (parsedBatch.value.length > 0) {
    const rawTarget = batchGroup.value.trim() || form.group;
    const targetGroup = normalizeGroupName(rawTarget);
    const prefix = extractGroupPrefix(targetGroup);
    let nextIdx = getNextGroupIndex(props.accounts || [], targetGroup);

    const list = parsedBatch.value.map((acc) => {
      const finalGroup = normalizeGroupName(acc.group) || targetGroup;
      let finalName = (acc.account_name || '').trim();
      if (!finalName && finalGroup) {
        if (finalGroup === targetGroup) {
          finalName = generateGroupAlias(prefix, nextIdx++);
        } else {
          const accPrefix = extractGroupPrefix(finalGroup);
          finalName = generateGroupAlias(
            accPrefix,
            getNextGroupIndex(props.accounts || [], finalGroup)
          );
        }
      }
      return {
        ...acc,
        group: finalGroup,
        account_name: finalName || (acc.account_email ? acc.account_email.split('@')[0] : ''),
      };
    });
    emit('batch-save', list);
  }
}

onMounted(() => {
  if (props.account) {
    Object.assign(form, props.account);
    checkTotpPreview();
  }
});

async function checkTotpPreview() {
  const secret = form.two_factor_secret.trim().replace(/\s+/g, '').toUpperCase();
  if (!secret) {
    totpPreview.value = null;
    totpError.value = null;
    return;
  }
  try {
    const res = await api.getTotp(secret);
    totpPreview.value = res;
    totpError.value = null;
  } catch (err: unknown) {
    totpPreview.value = null;
    totpError.value = err instanceof Error ? err.message : String(err);
  }
}

function generateStrongPassword() {
  const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^&*()_+-=';
  let pwd = '';
  const cryptoObj = window.crypto || (window as unknown as { msCrypto: Crypto }).msCrypto;
  const values = new Uint32Array(16);
  cryptoObj.getRandomValues(values);
  for (let i = 0; i < 16; i++) {
    pwd += chars[values[i] % chars.length];
  }
  form.password = pwd;
  form.password_modified = true;
  showPassword.value = true;
}

function openDatePicker(e: MouseEvent) {
  const target = e.target as HTMLInputElement;
  if (target && typeof target.showPicker === 'function') {
    try {
      target.showPicker();
    } catch {
      // ignore
    }
  }
}

function handleSave() {
  saving.value = true;
  const finalGroup = normalizeGroupName(form.group);
  let finalName = form.account_name.trim();
  if (!finalName && finalGroup) {
    const prefix = extractGroupPrefix(finalGroup);
    const nextIdx = getNextGroupIndex(props.accounts || [], finalGroup);
    finalName = generateGroupAlias(prefix, nextIdx);
  } else if (!finalName) {
    finalName = form.account_email.trim().split('@')[0];
  }

  const payload: GoogleAccount = {
    ...form,
    group: finalGroup,
    account_email: form.account_email.trim(),
    account_name: finalName,
    password: form.password.trim(),
    recovery_email: form.recovery_email.trim(),
    recovery_phone: form.recovery_phone.trim(),
    two_factor_secret: form.two_factor_secret.trim().replace(/\s+/g, '').toUpperCase(),
    initial_two_factor_secret: form.initial_two_factor_secret.trim().replace(/\s+/g, '').toUpperCase(),
  };
  emit('save', payload);
}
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
  max-width: 660px;
  max-height: 90vh;
  overflow-y: auto;
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.6);
  display: flex;
  flex-direction: column;
  scrollbar-width: thin;
  scrollbar-color: rgba(148, 163, 184, 0.25) transparent;
}

.modal-content::-webkit-scrollbar {
  width: 6px;
}
.modal-content::-webkit-scrollbar-track {
  background: transparent;
}
.modal-content::-webkit-scrollbar-thumb {
  background: rgba(148, 163, 184, 0.25);
  border-radius: 9999px;
}
.modal-content::-webkit-scrollbar-thumb:hover {
  background: rgba(148, 163, 184, 0.45);
}

.modal-header {
  padding: 14px 20px;
  border-bottom: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.modal-title-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.modal-header h2 {
  font-size: 1.05rem;
  font-weight: 700;
  color: var(--text-main, #f8fafc);
  margin: 0;
}

.type-pill {
  font-size: 0.72rem;
  padding: 2px 8px;
  border-radius: 999px;
  font-weight: 600;
}
.type-pill.google { background: rgba(59, 130, 246, 0.2); color: #60a5fa; }
.type-pill.chatgpt { background: rgba(16, 185, 129, 0.2); color: #34d399; }
.type-pill.other { background: rgba(148, 163, 184, 0.2); color: #94a3b8; }

.close-btn {
  background: none;
  border: none;
  color: var(--text-muted, #94a3b8);
  font-size: 1.3rem;
  cursor: pointer;
  padding: 2px 6px;
  border-radius: 6px;
  line-height: 1;
}
.close-btn:hover {
  background: rgba(255, 255, 255, 0.08);
  color: #fff;
}

/* 智能粘贴 */
.smart-paste-section {
  padding: 12px 20px;
  background: rgba(15, 23, 42, 0.45);
  border-bottom: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
}

.smart-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 6px;
}

.smart-title {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 0.82rem;
  font-weight: 700;
  color: #38bdf8;
}

.smart-tag {
  font-size: 0.7rem;
  font-weight: 400;
  color: #94a3b8;
}

.clear-link {
  background: none;
  border: none;
  color: #ef4444;
  font-size: 0.75rem;
  cursor: pointer;
}

.smart-textarea {
  width: 100%;
  background: #0f172a;
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  color: #e2e8f0;
  border-radius: 6px;
  padding: 8px 10px;
  font-size: 0.82rem;
  resize: vertical;
  box-sizing: border-box;
  transition: border-color 0.15s, box-shadow 0.15s;
}
.smart-textarea:focus {
  border-color: #38bdf8;
  outline: none;
  box-shadow: 0 0 0 2px rgba(56, 189, 248, 0.2);
}

.batch-banner {
  margin-top: 8px;
  background: rgba(16, 185, 129, 0.12);
  border: 1px solid rgba(16, 185, 129, 0.3);
  border-radius: 6px;
  padding: 8px 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.batch-info {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 0.8rem;
  color: #a7f3d0;
}
.batch-icon { font-size: 1.3rem; }

.batch-preview-list {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin-top: 4px;
}
.batch-item-pill {
  background: rgba(0, 0, 0, 0.3);
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 0.7rem;
  color: #cbd5e1;
}

.btn-batch-import {
  background: #059669;
  color: #fff;
  border: none;
  border-radius: 6px;
  padding: 6px 12px;
  font-size: 0.82rem;
  font-weight: 700;
  cursor: pointer;
  white-space: nowrap;
}
.btn-batch-import:hover { background: #10b981; }

.single-parsed-banner {
  margin-top: 6px;
  font-size: 0.78rem;
  color: #34d399;
}

.modal-form {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.type-selector {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}

.radio-pill {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 6px 10px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 6px;
  cursor: pointer;
  font-size: 0.82rem;
  font-weight: 500;
  color: #cbd5e1;
  transition: all 0.15s;
}
.radio-pill input { display: none; }
.radio-pill.active {
  background: rgba(56, 189, 248, 0.15);
  border-color: #38bdf8;
  color: #38bdf8;
  font-weight: 600;
}

.form-row {
  display: flex;
  gap: 12px;
}
.flex-1 { flex: 1; min-width: 0; }
.flex-2 { flex: 2; min-width: 0; }

.form-group {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.label-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 22px;
  height: 22px;
  line-height: 22px;
}

.label-header label {
  font-size: 0.82rem;
  font-weight: 600;
  color: var(--text-muted, #94a3b8);
  white-space: nowrap;
}
.required { color: #f43f5e; }

.label-right {
  display: flex;
  align-items: center;
  gap: 10px;
}

.checkbox-inline {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 0.76rem;
  color: #cbd5e1;
  cursor: pointer;
  user-select: none;
}
.checkbox-inline input { cursor: pointer; }
.locked-text { color: #34d399; font-weight: 600; }
.authed-text { color: #34d399; font-weight: 600; }
.field-hint { font-size: 0.72rem; color: #64748b; margin: 2px 0 0; }

.text-btn {
  background: none;
  border: none;
  color: #38bdf8;
  font-size: 0.76rem;
  cursor: pointer;
  padding: 0;
}
.text-btn:hover { text-decoration: underline; }

.account-modal-group-select {
  display: flex;
  align-items: center;
  height: 38px;
  box-sizing: border-box;
}

input[type="text"],
input[type="email"],
input[type="password"],
input[type="date"],
select {
  height: 38px;
  box-sizing: border-box;
  background: rgba(15, 23, 42, 0.7);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 6px;
  padding: 7px 11px;
  color: var(--text-main, #f8fafc);
  font-size: 0.85rem;
  width: 100%;
  color-scheme: dark;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}

textarea {
  background: rgba(15, 23, 42, 0.7);
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  border-radius: 6px;
  padding: 7px 11px;
  color: var(--text-main, #f8fafc);
  font-size: 0.85rem;
  box-sizing: border-box;
  width: 100%;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
}

input:focus, select:focus, textarea:focus {
  outline: none;
  border-color: #38bdf8;
  box-shadow: 0 0 0 2px rgba(56, 189, 248, 0.2);
}

input[type="date"] {
  cursor: pointer;
}
input[type="date"]::-webkit-calendar-picker-indicator {
  filter: invert(0.8) brightness(1.2);
  cursor: pointer;
  opacity: 0.75;
  transition: opacity 0.15s;
}
input[type="date"]::-webkit-calendar-picker-indicator:hover {
  opacity: 1;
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
  background: none;
  border: none;
  color: var(--text-muted, #94a3b8);
  font-size: 0.76rem;
  cursor: pointer;
  padding: 4px 6px;
}

.mono {
  font-family: ui-monospace, Consolas, Monaco, monospace;
}

.totp-preview-badge {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 0.78rem;
  color: #34d399;
  background: rgba(16, 185, 129, 0.12);
  padding: 4px 8px;
  border-radius: 6px;
  margin-top: 3px;
}
.preview-icon { font-weight: bold; }

.totp-error-badge {
  font-size: 0.76rem;
  color: #fb7185;
  background: rgba(244, 63, 94, 0.1);
  padding: 4px 8px;
  border-radius: 6px;
  margin-top: 3px;
}

.batch-group-assign {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 5px;
  font-size: 0.78rem;
  color: #cbd5e1;
}

.batch-assign-label {
  font-weight: 500;
  color: #94a3b8;
}

.auto-alias-btn {
  font-size: 11px;
  color: #38bdf8;
  padding: 1px 6px;
  background: rgba(56, 189, 248, 0.1);
  border-radius: 4px;
}
.auto-alias-btn:hover {
  background: rgba(56, 189, 248, 0.2);
  color: #bae6fd;
}

.batch-alias-hint {
  font-size: 11px;
  color: #34d399;
  background: rgba(52, 211, 153, 0.1);
  padding: 2px 6px;
  border-radius: 4px;
}

.modal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 4px;
  padding-top: 12px;
  border-top: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
}

.btn-secondary {
  background: rgba(255, 255, 255, 0.08);
  color: #cbd5e1;
  border: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  padding: 7px 16px;
  border-radius: 6px;
  font-size: 0.85rem;
  cursor: pointer;
  transition: all 0.15s ease;
}
.btn-secondary:hover {
  background: rgba(255, 255, 255, 0.14);
  color: #fff;
}

.btn-primary {
  background: #0284c7;
  color: #fff;
  border: none;
  padding: 7px 20px;
  border-radius: 6px;
  font-size: 0.85rem;
  font-weight: 600;
  cursor: pointer;
  transition: background 0.15s ease;
}
.btn-primary:hover:not(:disabled) { background: #0369a1; }
.btn-primary:disabled { opacity: 0.6; cursor: not-allowed; }
</style>
