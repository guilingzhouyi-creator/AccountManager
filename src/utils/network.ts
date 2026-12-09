/**
 * Module: Network & Loopback URL Classification Utility
 * File Path: src/utils/network.ts
 * Architecture Role: Shared Proxy Host Validation Helper
 * Responsibilities:
 *   - Identify whether a proxy URL targets a local loopback host.
 */

/**
 * Check whether a proxy URL targets a local loopback interface
 * (`127.0.0.1`, `localhost`, `::1`, `0.0.0.0`).
 */
export function isLoopbackProxyUrl(proxyUrl?: string | null): boolean {
  const raw = (proxyUrl || '').trim().toLowerCase();
  if (!raw) return false;
  try {
    const normalized = raw.includes('://') ? raw : `http://${raw}`;
    const parsed = new URL(normalized);
    const host = parsed.hostname.replace(/^\[|\]$/g, '');
    return host === '127.0.0.1' || host === 'localhost' || host === '::1' || host === '0.0.0.0';
  } catch {
    return (
      raw.includes('127.0.0.1') ||
      raw.includes('localhost') ||
      raw.includes('[::1]') ||
      raw.includes('::1:')
    );
  }
}
