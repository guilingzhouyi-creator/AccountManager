/**
 * Module: Presentation Layer Data Masking & Secret Normalizer
 * File Path: src/utils/mask.ts
 * Architecture Role: Presentation Utility & Visual Privacy Protection
 * Dependencies & Triggers:
 *   - Used across account list UI, modal views, and clipboard export routines.
 * Responsibilities:
 *   - Mask email addresses, passwords, and 2FA secrets for shoulder-surfing protection.
 *   - Normalize RFC 3548 Base32 strings (remove whitespace, dashes, and ensure padding).
 * Exit Semantics & Design Rationale:
 *   - Idempotent pure string transformers with zero side-effects.
 *   - Human-Recoverable Operations Protocol:
 *     - Blank Inputs: Safely returns empty string without throwing null reference exceptions.
 *   - Agent Quick Reference:
 *     - Primary exports: `normalizeSecret()`, `maskEmail()`, `maskPassword()`, `maskSecret()`
 */

/**
 * Clean and normalize RFC 3548 Base32 two-factor authentication secret strings.
 */
export function normalizeSecret(val: string): string {
  if (!val) return '';
  const cleaned = val.replace(/[\s\-]/g, '').toUpperCase();
  const padLen = (8 - (cleaned.length % 8)) % 8;
  return cleaned + '='.repeat(padLen);
}

/**
 * Mask an email address to conceal the mailbox identity while preserving domain hints.
 */
export function maskEmail(email: string): string {
  if (!email || !email.trim()) return '';
  const s = email.trim();
  if (s.includes('@')) {
    const atIdx = s.indexOf('@');
    const local = s.slice(0, atIdx);
    const domain = s.slice(atIdx + 1);
    if (local.length > 5) {
      return `${local.slice(0, 3)}***${local.slice(-2)}@${domain}`;
    }
    if (local.length >= 2) {
      return `${local[0]}***${local.slice(-1)}@${domain}`;
    }
    return `${local}***@${domain}`;
  }
  if (s.length > 5) {
    return `${s.slice(0, 3)}***${s.slice(-2)}`;
  }
  return `${s}***`;
}

/**
 * Replace account passwords with fixed-width bullet mask tokens.
 */
export function maskPassword(password: string): string {
  if (!password) return '';
  return '••••••••';
}

/**
 * Partially mask 2FA secret keys, preserving leading and trailing 4 characters.
 */
export function maskSecret(secret: string): string {
  if (!secret) return '';
  const cleaned = secret.replace(/[\s\-]/g, '').toUpperCase();
  if (cleaned.length > 8) {
    return `${cleaned.slice(0, 4)}****${cleaned.slice(-4)}`;
  }
  return '****';
}

