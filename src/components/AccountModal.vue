<template>
  <div class="modal-overlay" @click.self="$emit('close')">
    <div class="modal-content">
      <div class="modal-header">
        <h2>{{ isEdit ? '编辑 Google 账号' : '新增 Google 账号' }}</h2>
        <button class="close-btn" @click="$emit('close')">×</button>
      </div>

      <form @submit.prevent="handleSave" class="modal-form">
        <div class="form-row">
          <div class="form-group flex-1">
            <label>账号邮箱 <span class="required">*</span></label>
            <input
              type="email"
              v-model="form.account_email"
              placeholder="例如: example@gmail.com"
              required
            />
          </div>
          <div class="form-group flex-1">
            <label>账号名 / 别名 <span class="required">*</span></label>
            <input
              type="text"
              v-model="form.account_name"
              placeholder="例如: 个人主号 / Google Cloud"
              required
            />
          </div>
        </div>

        <div class="form-group">
          <div class="label-with-action">
            <label>账号密码 <span class="required">*</span></label>
            <button type="button" class="text-btn" @click="generateStrongPassword">
              ⚡ 随机生成强密码
            </button>
          </div>
          <div class="password-wrapper">
            <input
              :type="showPassword ? 'text' : 'password'"
              v-model="form.password"
              placeholder="请输入账号登录密码"
              required
            />
            <button type="button" class="toggle-eye" @click="showPassword = !showPassword">
              {{ showPassword ? '隐藏' : '显示' }}
            </button>
          </div>
        </div>

        <div class="form-row">
          <div class="form-group flex-1">
            <label>辅助邮箱</label>
            <input
              type="email"
              v-model="form.recovery_email"
              placeholder="例如: backup@outlook.com"
            />
          </div>
          <div class="form-group flex-1">
            <label>辅助电话</label>
            <input
              type="text"
              v-model="form.recovery_phone"
              placeholder="例如: +86 13800138000"
            />
          </div>
        </div>

        <div class="form-group">
          <label>2FA 密钥 (Google Authenticator Secret)</label>
          <input
            type="text"
            v-model="form.two_factor_secret"
            @input="checkTotpPreview"
            placeholder="例如: JBSWY3DPEHPK3PXP (Base32 格式)"
            class="mono"
          />
          <div v-if="totpPreview" class="totp-preview-badge">
            <span class="preview-icon">✓</span>
            <span>2FA 密钥解析成功，实时动态码: <strong class="mono">{{ totpPreview.code }}</strong> (剩余 {{ totpPreview.remaining_seconds }}s)</span>
          </div>
          <div v-else-if="totpError" class="totp-error-badge">
            <span>⚠️ {{ totpError }}</span>
          </div>
        </div>

        <div class="form-group">
          <label>备注说明 (可保存 8 位备用安全码、注册时间等)</label>
          <textarea
            v-model="form.notes"
            rows="3"
            placeholder="如备用验证码：12345678, 87654321..."
          ></textarea>
        </div>

        <div class="modal-actions">
          <button type="button" class="btn-secondary" @click="$emit('close')">取消</button>
          <button type="submit" class="btn-primary" :disabled="saving">
            {{ saving ? '保存中...' : (isEdit ? '保存更改' : '确认新增') }}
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

const props = defineProps<{
  account?: GoogleAccount | null;
}>();

const emit = defineEmits(['close', 'saved']);

const isEdit = computed(() => !!props.account);
const showPassword = ref(false);
const saving = ref(false);

const form = reactive({
  id: '',
  account_email: '',
  account_name: '',
  password: '',
  recovery_email: '',
  recovery_phone: '',
  two_factor_secret: '',
  notes: '',
  created_at: 0,
  updated_at: 0,
});

const totpPreview = ref<TotpResult | null>(null);
const totpError = ref('');

onMounted(() => {
  if (props.account) {
    Object.assign(form, props.account);
    if (form.two_factor_secret) {
      checkTotpPreview();
    }
  }
});

const generateStrongPassword = () => {
  const chars = 'abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#$%^&*()_+';
  let pwd = '';
  const cryptoObj = window.crypto || (window as any).msCrypto;
  const values = new Uint32Array(16);
  cryptoObj.getRandomValues(values);
  for (let i = 0; i < 16; i++) {
    pwd += chars[values[i] % chars.length];
  }
  form.password = pwd;
  showPassword.value = true;
};

const checkTotpPreview = async () => {
  const secret = form.two_factor_secret.trim();
  if (!secret) {
    totpPreview.value = null;
    totpError.value = '';
    return;
  }
  try {
    const res = await api.getTotp(secret);
    totpPreview.value = res;
    totpError.value = '';
  } catch (err) {
    totpPreview.value = null;
    totpError.value = 'Base32 格式无效或包含非法字符';
  }
};

const handleSave = async () => {
  saving.value = true;
  try {
    if (isEdit.value) {
      const updated = await api.updateAccount(form as GoogleAccount);
      emit('saved', updated);
    } else {
      const created = await api.createAccount(form);
      emit('saved', created);
    }
    emit('close');
  } catch (err) {
    alert(`保存失败: ${err}`);
  } finally {
    saving.value = false;
  }
};
</script>

<style scoped>
.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 20px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border-color);
}

.modal-header h2 {
  font-size: 18px;
  font-weight: 600;
}

.close-btn {
  background: transparent;
  color: var(--text-muted);
  font-size: 24px;
  line-height: 1;
}
.close-btn:hover {
  color: var(--text-main);
}

.modal-form {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.form-row {
  display: flex;
  gap: 16px;
}

.flex-1 {
  flex: 1;
}

.form-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.form-group label {
  font-size: 13px;
  font-weight: 500;
  color: var(--text-muted);
}

.required {
  color: var(--danger);
}

.label-with-action {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.text-btn {
  background: transparent;
  color: var(--accent);
  font-size: 12px;
  padding: 0;
}
.text-btn:hover {
  text-decoration: underline;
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
  background: transparent;
  color: var(--text-muted);
  font-size: 12px;
  padding: 4px 8px;
}

.totp-preview-badge {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--success);
  background-color: rgba(16, 185, 129, 0.1);
  padding: 6px 10px;
  border-radius: 6px;
  margin-top: 4px;
}

.preview-icon {
  font-weight: bold;
}

.totp-error-badge {
  font-size: 12px;
  color: var(--danger);
  background-color: rgba(239, 68, 68, 0.1);
  padding: 6px 10px;
  border-radius: 6px;
  margin-top: 4px;
}

.modal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 12px;
  margin-top: 12px;
  padding-top: 16px;
  border-top: 1px solid var(--border-color);
}
</style>
