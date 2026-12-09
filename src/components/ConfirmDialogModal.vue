<template>
  <BaseModal
    v-if="dialogState.open"
    max-width="460px"
    :z-index="12000"
    :aria-label="dialogState.title"
    @close="resolveConfirm(false)"
  >
    <div class="modal-header">
      <div class="confirm-title-row">
        <span class="confirm-icon">{{ iconSymbol }}</span>
        <h3>{{ dialogState.title }}</h3>
      </div>
      <button type="button" class="close-btn" @click="resolveConfirm(false)">×</button>
    </div>

    <div class="confirm-body">
      <p class="confirm-message">{{ dialogState.message }}</p>
    </div>

    <div class="confirm-footer">
      <button type="button" class="btn-secondary" @click="resolveConfirm(false)">
        {{ dialogState.cancelText || '取消' }}
      </button>
      <button
        type="button"
        class="btn-confirm-action"
        :class="dialogState.tone"
        @click="resolveConfirm(true)"
      >
        {{ dialogState.confirmText || '确认' }}
      </button>
    </div>
  </BaseModal>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import BaseModal from './BaseModal.vue';
import { useConfirmDialog } from '../composables/useConfirmDialog';

const { dialogState, resolveConfirm } = useConfirmDialog();

const iconSymbol = computed(() => {
  if (dialogState.value.tone === 'danger') return '⚠️';
  if (dialogState.value.tone === 'warning') return '🛡️';
  return 'ℹ️';
});
</script>

<style scoped>
.confirm-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.modal-header h3 {
  margin: 0;
  font-size: 1rem;
  font-weight: 700;
  color: #f8fafc;
}

.confirm-icon {
  font-size: 1.15rem;
}

.confirm-body {
  padding: 18px 20px;
}

.confirm-message {
  margin: 0;
  font-size: 0.9rem;
  line-height: 1.6;
  color: #cbd5e1;
  white-space: pre-line;
}

.confirm-footer {
  padding: 12px 20px;
  border-top: 1px solid var(--border-color, rgba(51, 65, 85, 0.6));
  background: rgba(15, 23, 42, 0.45);
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}

.btn-confirm-action {
  border: none;
  border-radius: 6px;
  padding: 8px 16px;
  font-size: 0.85rem;
  font-weight: 600;
  color: #fff;
  cursor: pointer;
  transition: opacity 0.15s;
}

.btn-confirm-action.default {
  background: linear-gradient(135deg, #38bdf8, #0284c7);
}

.btn-confirm-action.warning {
  background: linear-gradient(135deg, #f59e0b, #d97706);
}

.btn-confirm-action.danger {
  background: linear-gradient(135deg, #f43f5e, #e11d48);
}

.btn-confirm-action:hover {
  opacity: 0.92;
}
</style>
