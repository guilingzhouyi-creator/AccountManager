/**
 * Module: Cross-Context Clipboard Copy Helper
 * File Path: src/utils/clipboard.ts
 * Architecture Role: Presentation Layer Utility
 * Responsibilities:
 *   1. Write text to the system clipboard via the async Clipboard API.
 *   2. Fall back to hidden textarea + execCommand when Clipboard API is restricted.
 */

const DEFAULT_SENSITIVE_TTL_MS = 30_000;
let sensitiveClearTimer: number | null = null;
let lastSensitiveText: string | null = null;

/**
 * Copies text to clipboard using modern Clipboard API with DOM textarea fallback.
 *
 * @param text String content to copy to the system clipboard.
 * @returns True when at least one clipboard strategy succeeds; otherwise false.
 */
export async function copyToClipboard(text: string): Promise<boolean> {
  if (!text) return false;

  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (err) {
      // Fallback below handles non-HTTPS or WebView permission restrictions.
      console.warn('[Clipboard] navigator.clipboard.writeText fallback:', err);
    }
  }

  if (typeof document === 'undefined' || !document.body) {
    return false;
  }

  const textarea = document.createElement('textarea');
  textarea.value = text;
  textarea.setAttribute('readonly', '');
  textarea.style.position = 'fixed';
  textarea.style.top = '-9999px';
  textarea.style.left = '-9999px';
  textarea.style.opacity = '0';

  document.body.appendChild(textarea);
  try {
    textarea.focus();
    textarea.select();
    textarea.setSelectionRange(0, textarea.value.length);
    return document.execCommand('copy');
  } catch (err) {
    console.warn('[Clipboard] execCommand copy fallback failed:', err);
    return false;
  } finally {
    document.body.removeChild(textarea);
  }
}

/**
 * Immediately clears the clipboard if a tracked sensitive secret was copied earlier.
 */
export async function clearSensitiveClipboardNow(): Promise<void> {
  if (sensitiveClearTimer !== null) {
    window.clearTimeout(sensitiveClearTimer);
    sensitiveClearTimer = null;
  }
  const tracked = lastSensitiveText;
  lastSensitiveText = null;
  if (!tracked || typeof navigator === 'undefined' || !navigator.clipboard?.writeText) {
    return;
  }
  try {
    if (typeof navigator.clipboard.readText === 'function') {
      const current = await navigator.clipboard.readText().catch(() => null);
      if (current !== null && current !== tracked) {
        return;
      }
    }
    await navigator.clipboard.writeText('');
  } catch (err) {
    console.warn('[Clipboard] clearSensitiveClipboardNow skipped:', err);
  }
}

/**
 * Copies sensitive secret text (password, TOTP) and schedules automatic clipboard wiping after TTL.
 */
export async function copySensitiveToClipboard(
  text: string,
  ttlMs: number = DEFAULT_SENSITIVE_TTL_MS,
): Promise<boolean> {
  const ok = await copyToClipboard(text);
  if (!ok || typeof window === 'undefined') {
    return ok;
  }
  if (sensitiveClearTimer !== null) {
    window.clearTimeout(sensitiveClearTimer);
    sensitiveClearTimer = null;
  }
  lastSensitiveText = text;
  if (ttlMs > 0) {
    sensitiveClearTimer = window.setTimeout(() => {
      sensitiveClearTimer = null;
      void clearSensitiveClipboardNow();
    }, ttlMs);
  }
  return true;
}
