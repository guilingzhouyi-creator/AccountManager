/**
 * 快递地址式智能容错账号解析器
 */

import { normalizeSecret } from './mask.ts';

export interface ParsedRecord {
  id?: string;
  account_type: string;
  account_email: string;
  account_name: string;
  password: string;
  password_modified: boolean;
  recovery_email: string;
  recovery_phone: string;
  two_factor_secret: string;
  initial_two_factor_secret: string;
  twofa_modified: boolean;
  purchase_date: string;
  deactivated_date: string;
  reg_year: string;
  reg_region: string;
  notes: string;
  group?: string;
  fp_config_json?: string;
  proxy_url?: string;
  proxy_node?: string;
  node_locked?: boolean;
  created_at?: number;
  updated_at?: number;
}

export interface UsageInfo {
  status: 'active' | 'deactivated';
  statusLabel: string;
  status_label: string;
  color: string;
  days: number | null;
  durationText: string;
}

export function normalizeDateStr(val: string, defaultYear?: number): string {
  val = (val || '').trim();
  if (!val) return '';
  const year = defaultYear || new Date().getFullYear();

  // YYYY-MM-DD or YYYY/MM/DD or YYYY.MM.DD
  const mFull = val.match(/^(\d{4})[-/\.](\d{1,2})[-/\.](\d{1,2})$/);
  if (mFull) {
    const y = parseInt(mFull[1], 10);
    const m = parseInt(mFull[2], 10);
    const d = parseInt(mFull[3], 10);
    if (m >= 1 && m <= 12 && d >= 1 && d <= 31) {
      return `${y.toString().padStart(4, '0')}-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}`;
    }
  }

  // MMDD (e.g. 1021)
  const mShort = val.match(/^(\d{2})(\d{2})$/);
  if (mShort) {
    const m = parseInt(mShort[1], 10);
    const d = parseInt(mShort[2], 10);
    if (m >= 1 && m <= 12 && d >= 1 && d <= 31) {
      return `${year.toString().padStart(4, '0')}-${m.toString().padStart(2, '0')}-${d.toString().padStart(2, '0')}`;
    }
  }

  return val;
}

function parseDate(dStr: string): Date | null {
  if (!dStr || !dStr.trim()) return null;
  const norm = normalizeDateStr(dStr.trim());
  const parts = norm.split('-');
  if (parts.length === 3) {
    const y = parseInt(parts[0], 10);
    const m = parseInt(parts[1], 10) - 1;
    const d = parseInt(parts[2], 10);
    const dt = new Date(y, m, d);
    if (!isNaN(dt.getTime())) return dt;
  }
  return null;
}

export function computeUsageInfo(
  purchaseDate: string,
  deactivatedDate: string,
  todayStr?: string
): UsageInfo {
  const pDt = parseDate(purchaseDate);
  const dDt = parseDate(deactivatedDate);
  const tDt = todayStr ? parseDate(todayStr) : new Date();

  if (dDt !== null) {
    let days: number | null = null;
    let durationText = '已停用';
    if (pDt !== null) {
      const diffTime = dDt.getTime() - pDt.getTime();
      days = Math.max(Math.floor(diffTime / (1000 * 60 * 60 * 24)), 0);
      durationText = days > 0 ? `共使用 ${days} 天` : '共使用 <1 天';
    }
    return {
      status: 'deactivated',
      statusLabel: '已停用',
      status_label: `已停用 · ${durationText}`,
      color: 'gray',
      days,
      durationText,
    };
  }

  let days: number | null = null;
  let durationText = '使用中';
  if (pDt !== null && tDt !== null) {
    const diffTime = tDt.getTime() - pDt.getTime();
    days = Math.max(Math.floor(diffTime / (1000 * 60 * 60 * 24)), 0);
    durationText = days > 0 ? `已使用 ${days} 天` : '今日启用';
  }
  return {
    status: 'active',
    statusLabel: '使用中',
    status_label: `使用中 · ${durationText}`,
    color: 'green',
    days,
    durationText,
  };
}

function isLikelyBase32Secret(val: string): boolean {
  const cleaned = val.replace(/[\s\-]/g, '').toUpperCase();
  return cleaned.length >= 16 && /^[A-Z2-7]+=*$/.test(cleaned);
}

function isLikelyYear(val: string): boolean {
  return /^(199\d|20[0-3]\d)$/.test(val.trim());
}

function isMmddOrDate(val: string): boolean {
  const s = val.trim();
  if (/^\d{4}[-/\.]\d{1,2}[-/\.]\d{1,2}$/.test(s)) return true;
  const m = s.match(/^(\d{2})(\d{2})$/);
  if (m) {
    const month = parseInt(m[1], 10);
    const day = parseInt(m[2], 10);
    return month >= 1 && month <= 12 && day >= 1 && day <= 31;
  }
  return false;
}

function defaultRecord(): ParsedRecord {
  return {
    account_type: 'ChatGPT',
    account_email: '',
    account_name: '',
    password: '',
    password_modified: false,
    recovery_email: '',
    recovery_phone: '',
    two_factor_secret: '',
    initial_two_factor_secret: '',
    twofa_modified: false,
    purchase_date: '',
    deactivated_date: '',
    reg_year: '',
    reg_region: '',
    notes: '',
    group: '',
    proxy_url: '',
    proxy_node: '',
    node_locked: false,
  };
}

export function parseSingleLine(line: string, _defaultYear?: number): ParsedRecord | null {
  line = line.trim();
  if (!line) return null;

  let parts: string[] = [];
  if (line.includes('---')) {
    parts = line.split(/-{3,}/).map((p) => p.trim());
  } else if (line.includes('|')) {
    parts = line.split('|').map((p) => p.trim());
  } else if (line.includes('\t')) {
    parts = line.split('\t').map((p) => p.trim());
  } else {
    // 兼容 4 位一组 Base32 (如 ABCD EFGH IJKL MNOP)
    const collapsed = line.replace(
      /\b([A-Za-z2-7]{4})(?:[\s\-]+([A-Za-z2-7]{4})){3,}\b/g,
      (m) => m.replace(/[\s\-]+/g, '').toUpperCase()
    );
    parts = collapsed.split(/\s{2,}/).map((p) => p.trim());
  }

  parts = parts.filter((p) => p !== '');
  if (parts.length === 0) return null;
  if (parts.length === 1 && !parts[0].includes('@') && isLikelyBase32Secret(parts[0])) {
    return null;
  }

  const result = defaultRecord();
  result.account_email = parts[0] || '';
  result.password = parts[1] || '';

  // 优先提取显式分组标签 (如 [分组:开发测试] 或 group:team)
  const remainingParts: string[] = [parts[0], parts[1]];
  for (let i = 2; i < parts.length; i++) {
    const p = parts[i];
    const mGrp = p.match(/^(?:\[?(?:分组|组|group|category)[:：]\s*([^\]]+)\]?)$/i);
    if (mGrp && !result.group) {
      result.group = mGrp[1].trim();
    } else {
      remainingParts.push(p);
    }
  }
  parts = remainingParts;

  if (result.account_email.toLowerCase().endsWith('@gmail.com')) {
    result.account_type = 'Google';
  }

  if (parts.length === 3) {
    const third = parts[2];
    if (third.includes('@') && !isLikelyBase32Secret(third)) {
      result.recovery_email = third;
    } else {
      result.two_factor_secret = normalizeSecret(third);
    }
    return result;
  }

  if (parts.length >= 6) {
    result.account_type = 'Google';
    result.recovery_email = parts[2];
    result.two_factor_secret = normalizeSecret(parts[3]);
    result.reg_year = parts[4];
    result.reg_region = parts[5];
    if (parts.length > 6) {
      result.notes = parts.slice(6).join(' | ');
    }
    return result;
  }

  // 4~5 段式启发式分配
  const extraNotes: string[] = [];
  for (const token of parts.slice(2)) {
    if (token.includes('@') && !result.recovery_email) {
      result.recovery_email = token;
      result.account_type = 'Google';
    } else if (isLikelyBase32Secret(token)) {
      const cleaned = normalizeSecret(token);
      if (!result.two_factor_secret) {
        result.two_factor_secret = cleaned;
      } else {
        result.initial_two_factor_secret = result.two_factor_secret;
        result.two_factor_secret = cleaned;
        result.twofa_modified = true;
      }
    } else if (isLikelyYear(token) && !result.reg_year) {
      result.reg_year = token;
      result.account_type = 'Google';
    } else if (!result.reg_region && token.length <= 32) {
      result.reg_region = token;
    } else {
      extraNotes.push(token);
    }
  }

  if (
    result.account_email.toLowerCase().endsWith('@gmail.com') &&
    (result.recovery_email || result.reg_year || result.reg_region)
  ) {
    result.account_type = 'Google';
  }

  if (extraNotes.length > 0) {
    for (let i = 0; i < extraNotes.length; i++) {
      const mGrp = extraNotes[i].match(/^(?:\[?(?:分组|组|group|category)[:：]\s*([^\]]+)\]?)$/i);
      if (mGrp) {
        result.group = mGrp[1].trim();
        extraNotes.splice(i, 1);
        break;
      }
    }
    if (extraNotes.length > 0) {
      result.notes = extraNotes.join(' | ');
    }
  }

  return result;
}

export function parseAccountText(rawText: string, defaultYear?: number): ParsedRecord[] {
  if (!rawText || !rawText.trim()) return [];

  const rawLines = rawText.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  if (rawLines.length === 0) return [];

  // 1. 跨行断行缝合预处理
  const stitched: string[] = [];
  for (const ln of rawLines) {
    const isStandaloneDate = /^[-|]+\s*(\d{4}|\d{4}[-/\.]\d{1,2}[-/\.]\d{1,2})\s*$/.test(ln);
    const isNew2fa = /^(?:新2FA|new\s*2fa)\s*[-|]+/i.test(ln);

    if (isStandaloneDate || isNew2fa) {
      stitched.push(ln);
    } else if ((ln.startsWith('---') || ln.startsWith('|')) && stitched.length > 0) {
      stitched[stitched.length - 1] += ln;
    } else if (
      stitched.length > 0 &&
      (stitched[stitched.length - 1].endsWith('---') || stitched[stitched.length - 1].endsWith('|'))
    ) {
      stitched[stitched.length - 1] += ln;
    } else {
      stitched.push(ln);
    }
  }

  // 2. 块分析：检测是否有结构化日期块或新 2FA
  const results: ParsedRecord[] = [];
  let currentRecord: ParsedRecord | null = null;

  for (const ln of stitched) {
    if (/^\d+\.$/.test(ln)) continue; // 跳过纯序号如 1. 2.

    // 检查是否为独立停用日期行 (如 '----1029' 或 '|1029')
    const mDeactOnly = ln.match(/^[-|]+\s*(\d{4}|\d{4}[-/\.]\d{1,2}[-/\.]\d{1,2})$/);
    if (mDeactOnly && isMmddOrDate(mDeactOnly[1])) {
      if (currentRecord) {
        currentRecord.deactivated_date = normalizeDateStr(mDeactOnly[1], defaultYear);
      }
      continue;
    }

    // 检查日期起止行 (如 '1021' 或 '1019----1029' 或 '1019|1029')
    const mDates = ln.match(/^(\d{4}|\d{4}[-/\.]\d{1,2}[-/\.]\d{1,2})(?:\s*[-|]+\s*(\d{4}|\d{4}[-/\.]\d{1,2}[-/\.]\d{1,2}))?$/);
    if (mDates && isMmddOrDate(mDates[1])) {
      if (currentRecord) {
        currentRecord.purchase_date = normalizeDateStr(mDates[1], defaultYear);
        if (mDates[2] && isMmddOrDate(mDates[2])) {
          currentRecord.deactivated_date = normalizeDateStr(mDates[2], defaultYear);
        }
      }
      continue;
    }

    // 检查新 2FA 行 (如 '新2FA----...' 或 '新2FA|...')
    const mNew2fa = ln.match(/^(?:新2FA|new\s*2fa)\s*[-|]+\s*(.+)$/i);
    if (mNew2fa) {
      if (currentRecord) {
        const secret = mNew2fa[1].trim();
        if (isLikelyBase32Secret(secret)) {
          if (!currentRecord.initial_two_factor_secret && currentRecord.two_factor_secret) {
            currentRecord.initial_two_factor_secret = currentRecord.two_factor_secret;
          }
          currentRecord.two_factor_secret = normalizeSecret(secret);
          currentRecord.twofa_modified = true;
        }
      }
      continue;
    }

    // 常规账号行解析
    const parsed = parseSingleLine(ln, defaultYear);
    if (parsed) {
      if (currentRecord) {
        results.push(currentRecord);
      }
      currentRecord = parsed;
    }
  }

  if (currentRecord) {
    results.push(currentRecord);
  }

  return results;
}
