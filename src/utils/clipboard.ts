/**
 * Module: Cross-Context Clipboard Copy Helper
 * File Path: src/utils/clipboard.ts
 * Architecture Role: Presentation Layer Utility
 * Responsibilities:
 *   1. Write text to the system clipboard via the async Clipboard API.
 *   2. Fall back to hidden textarea + execCommand when Clipboard API is restricted.
 */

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
    } catch {
      // Fallback below handles non-HTTPS or WebView permission restrictions.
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
  } catch {
    return false;
  } finally {
    document.body.removeChild(textarea);
  }
}
