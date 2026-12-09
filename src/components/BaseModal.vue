<template>
  <Teleport to="body">
    <div
      class="modal-overlay"
      :class="[overlayClass, variantOverlayClass]"
      :style="{ zIndex }"
      @click.self="handleBackdropClick"
    >
      <div
        class="modal-content"
        :class="[contentClass, variantCardClass, { 'modal-overflow-hidden': overflowHidden }]"
        :style="cardStyle"
        role="dialog"
        aria-modal="true"
        :aria-label="ariaLabel"
      >
        <slot />
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue';

const props = withDefaults(
  defineProps<{
    maxWidth?: string;
    width?: string;
    height?: string;
    maxHeight?: string;
    zIndex?: number;
    closeOnBackdrop?: boolean;
    closeOnEsc?: boolean;
    overflowHidden?: boolean;
    variant?: 'default' | 'log' | 'oauth' | 'warning';
    contentClass?: string;
    overlayClass?: string;
    ariaLabel?: string;
  }>(),
  {
    maxWidth: '640px',
    maxHeight: '90vh',
    zIndex: 1000,
    closeOnBackdrop: true,
    closeOnEsc: true,
    overflowHidden: false,
    variant: 'default',
  }
);

const emit = defineEmits<{
  (e: 'close'): void;
}>();

const variantOverlayClass = computed(() =>
  props.variant === 'default' ? '' : `modal-overlay--${props.variant}`
);

const variantCardClass = computed(() =>
  props.variant === 'default' ? '' : `modal-content--${props.variant}`
);

const cardStyle = computed(() => ({
  maxWidth: props.maxWidth,
  ...(props.width ? { width: props.width } : {}),
  ...(props.height ? { height: props.height } : {}),
  maxHeight: props.maxHeight,
}));

function handleBackdropClick() {
  if (props.closeOnBackdrop) {
    emit('close');
  }
}

const modalId = Symbol('base-modal');

function handleKeydown(e: KeyboardEvent) {
  if (!props.closeOnEsc || e.key !== 'Escape') return;
  if (activeModalStack[activeModalStack.length - 1] !== modalId) return;
  e.preventDefault();
  e.stopPropagation();
  emit('close');
}

onMounted(() => {
  activeModalStack.push(modalId);
  if (typeof document !== 'undefined') {
    document.body.style.overflow = 'hidden';
  }
  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', handleKeydown, true);
  }
});

onUnmounted(() => {
  const idx = activeModalStack.lastIndexOf(modalId);
  if (idx !== -1) activeModalStack.splice(idx, 1);
  if (typeof document !== 'undefined' && activeModalStack.length === 0) {
    document.body.style.overflow = '';
  }
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', handleKeydown, true);
  }
});
</script>

<script lang="ts">
const activeModalStack: symbol[] = [];
</script>

<style scoped>
.modal-overflow-hidden {
  overflow: hidden;
}

.modal-overlay--log {
  background: rgba(10, 15, 29, 0.75);
  backdrop-filter: blur(6px);
  padding: 24px;
}

.modal-content--log {
  background: #0d1117;
  box-shadow: 0 20px 50px rgba(0, 0, 0, 0.7);
  color: #c9d1d9;
}

.modal-overlay--oauth {
  background: rgba(10, 10, 15, 0.78);
  backdrop-filter: blur(8px);
}

.modal-content--oauth {
  background: #181825;
  border-color: rgba(51, 65, 85, 0.7);
  border-radius: 18px;
  box-shadow: 0 28px 80px rgba(0, 0, 0, 0.8);
}

.modal-overlay--warning {
  background: rgba(0, 0, 0, 0.82);
  backdrop-filter: blur(8px);
  padding: 20px;
}

.modal-content--warning {
  background: #0f172a;
  border-color: rgba(245, 158, 11, 0.55);
  border-radius: 16px;
  box-shadow: 0 25px 50px rgba(0, 0, 0, 0.9), 0 0 30px rgba(245, 158, 11, 0.25);
}
</style>
