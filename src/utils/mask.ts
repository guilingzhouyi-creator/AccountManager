/**
 * 数据脱敏与 2FA 密钥清洗工具
 */

export function normalizeSecret(val: string): string {
  if (!val) return '';
  const cleaned = val.replace(/[\s\-]/g, '').toUpperCase();
  const padLen = (8 - (cleaned.length % 8)) % 8;
  return cleaned + '='.repeat(padLen);
}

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

export function maskPassword(password: string): string {
  if (!password) return '';
  return '••••••••';
}

export function maskSecret(secret: string): string {
  if (!secret) return '';
  const cleaned = secret.replace(/[\s\-]/g, '').toUpperCase();
  if (cleaned.length > 8) {
    return `${cleaned.slice(0, 4)}****${cleaned.slice(-4)}`;
  }
  return '****';
}
