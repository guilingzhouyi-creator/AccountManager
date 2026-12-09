/**
 * Module: Global Non-Blocking Confirmation Dialog State
 * File Path: src/composables/useConfirmDialog.ts
 * Architecture Role: Promise-Based UI Dialog Controller
 * Responsibilities:
 *   - Coordinate dark-themed non-blocking confirm dialogs replacing native browser prompts.
 */

import { ref, type Ref } from 'vue';

/** Semantic visual severity tone for confirm dialogs. */
export type ConfirmTone = 'default' | 'danger' | 'warning';

/** Configuration payload accepted by `askConfirm`. */
export interface ConfirmDialogOptions {
  title: string;
  message: string;
  confirmText?: string;
  cancelText?: string;
  tone?: ConfirmTone;
}

/** Reactive dialog state plus open state flag. */
export interface PendingConfirmState extends ConfirmDialogOptions {
  open: boolean;
}

/** Composable return contract exposing dialog state and control methods. */
export interface UseConfirmDialogResult {
  dialogState: Ref<PendingConfirmState>;
  askConfirm: (options: ConfirmDialogOptions) => Promise<boolean>;
  resolveConfirm: (accepted: boolean) => void;
}

const dialogState = ref<PendingConfirmState>({
  open: false,
  title: '',
  message: '',
  confirmText: '确认',
  cancelText: '取消',
  tone: 'default',
});

let resolver: ((accepted: boolean) => void) | null = null;

/** Open a dark non-blocking promise-based confirmation dialog and await user choice. */
export function askConfirm(options: ConfirmDialogOptions): Promise<boolean> {
  if (resolver) {
    resolver(false);
    resolver = null;
  }
  dialogState.value = {
    open: true,
    title: options.title,
    message: options.message,
    confirmText: options.confirmText ?? '确认',
    cancelText: options.cancelText ?? '取消',
    tone: options.tone ?? 'default',
  };
  return new Promise<boolean>((resolve) => {
    resolver = resolve;
  });
}

/** Close the active confirmation dialog and resolve the pending promise. */
export function resolveConfirm(accepted: boolean): void {
  dialogState.value = {
    ...dialogState.value,
    open: false,
  };
  if (resolver) {
    const done = resolver;
    resolver = null;
    done(accepted);
  }
}

/** Access reactive confirmation dialog state and actions. */
export function useConfirmDialog(): UseConfirmDialogResult {
  return {
    dialogState,
    askConfirm,
    resolveConfirm,
  };
}
