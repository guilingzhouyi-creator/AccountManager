/**
 * Module: Account String & Structured Text Parser Engine
 * File Path: src/utils/parser.ts
 * Architecture Role: Presentation Utility & Data Ingestion Parsing
 * Dependencies & Triggers:
 *   - Invoked by `ExportImportModal.vue`, quick paste box, and batch import workflows.
 *   - Depends on `src/utils/mask.ts::normalizeSecret`.
 * Responsibilities:
 *   - Parse multi-delimiter account text (dashes `---`, pipes `|`, tabs, multi-spaces).
 *   - Auto-detect Google vs ChatGPT vs Other account types and extract 2FA secrets.
 *   - Stitch multiline clipboard paste artifacts (broken lines, post-purchase notes).
 *   - Compute usage lifecycle metrics (`computeUsageInfo`).
 * Exit Semantics & Design Rationale:
 *   - Robust and fault-tolerant: never throws on malformed user inputs;
 *     returns `null` or best-effort parsed object.
 *   - Human-Recoverable Operations Protocol:
 *     - Malformed Text: Unrecognized extra fields are safely preserved
 *       in `notes` rather than discarded.
 *   - Agent Quick Reference:
 *     - Primary exports: `parseSingleLine()`, `parseAccountText()`,
 *       `computeUsageInfo()`, `normalizeDateStr()`
 */

import { normalizeSecret } from './mask.ts';
import { TIME_CONSTANTS, DATE_BOUNDS, DELIMITERS, ACCOUNT_TYPES } from '../constants/index.ts';

const TYPE_GOOGLE = ACCOUNT_TYPES.GOOGLE;
const TYPE_CHATGPT = ACCOUNT_TYPES.CHATGPT;
const GMAIL_DOMAIN = ACCOUNT_TYPES.GMAIL_DOMAIN;
const MS_PER_DAY = TIME_CONSTANTS.MS_PER_DAY;
const MAX_MONTH = DATE_BOUNDS.MAX_MONTH;
const MAX_DAY = DATE_BOUNDS.MAX_DAY;
const PAD_ZERO = DATE_BOUNDS.PAD_ZERO;
const PIPE_DELIMITER = DELIMITERS.PIPE;
const MIN_BASE32_SECRET_LENGTH = 16;
const MAX_REGION_NAME_LENGTH = 32;

/**
 * Parsed account record data contract holding credentials, 2FA, and metadata.
 */
export interface ParsedRecord {
  id?: string;
  account_type: string;
  login_url?: string;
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

/**
 * Account usage lifecycle metrics (active days, deactivation duration).
 */
export interface UsageInfo {
  status: 'active' | 'deactivated';
  statusLabel: string;
  status_label: string;
  color: string;
  days: number | null;
  durationText: string;
}

/**
 * Normalize date strings into standard YYYY-MM-DD representation.
 */
export function normalizeDateStr(val: string, defaultYear?: number): string {
  val = (val || '').trim();
  if (!val) return '';
  const currentYear = defaultYear || new Date().getFullYear();

  // YYYY-MM-DD or YYYY/MM/DD or YYYY.MM.DD
  const mFull = val.match(/^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})$/);
  if (mFull) {
    const y = parseInt(mFull[1], 10);
    const m = parseInt(mFull[2], 10);
    const d = parseInt(mFull[3], 10);
    if (m >= 1 && m <= MAX_MONTH && d >= 1 && d <= MAX_DAY) {
      return `${y.toString().padStart(4, PAD_ZERO)}-${m.toString().padStart(2, PAD_ZERO)}-${d.toString().padStart(2, PAD_ZERO)}`;
    }
  }

  // MMDD (e.g. 1021)
  const mShort = val.match(/^(\d{2})(\d{2})$/);
  if (mShort) {
    const m = parseInt(mShort[1], 10);
    const d = parseInt(mShort[2], 10);
    if (m >= 1 && m <= MAX_MONTH && d >= 1 && d <= MAX_DAY) {
      return `${currentYear.toString().padStart(4, PAD_ZERO)}-${m.toString().padStart(2, PAD_ZERO)}-${d.toString().padStart(2, PAD_ZERO)}`;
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

/**
 * Compute active account duration and status metrics.
 */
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
      days = Math.max(Math.floor(diffTime / MS_PER_DAY), 0);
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
    days = Math.max(Math.floor(diffTime / MS_PER_DAY), 0);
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
  const cleaned = val.replace(/[\s-]/g, '').toUpperCase();
  return cleaned.length >= MIN_BASE32_SECRET_LENGTH && /^[A-Z2-7]+=*$/.test(cleaned);
}

function isLikelyYear(val: string): boolean {
  return /^(199\d|20[0-3]\d)$/.test(val.trim());
}

function isMmddOrDate(val: string): boolean {
  const s = val.trim();
  if (/^\d{4}[-/.]\d{1,2}[-/.]\d{1,2}$/.test(s)) return true;
  const m = s.match(/^(\d{2})(\d{2})$/);
  if (m) {
    const month = parseInt(m[1], 10);
    const day = parseInt(m[2], 10);
    return month >= 1 && month <= MAX_MONTH && day >= 1 && day <= MAX_DAY;
  }
  return false;
}

function defaultRecord(): ParsedRecord {
  return {
    account_type: TYPE_CHATGPT,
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

function splitTokens(line: string): string[] {
  let parts: string[] = [];
  if (line.includes('---')) {
    parts = line.split(/-{3,}/).map((p) => p.trim());
  } else if (line.includes(PIPE_DELIMITER)) {
    parts = line.split(PIPE_DELIMITER).map((p) => p.trim());
  } else if (line.includes('\t')) {
    parts = line.split('\t').map((p) => p.trim());
  } else {
    const collapsed = line.replace(
      /\b([A-Za-z2-7]{4})(?:[\s-]+([A-Za-z2-7]{4})){3,}\b/g,
      (m) => m.replace(/[\s-]+/g, '').toUpperCase()
    );
    parts = collapsed.split(/\s{2,}/).map((p) => p.trim());
  }
  return parts.filter(Boolean);
}

function extractGroupFromTokens(parts: string[]): { group?: string; cleaned: string[] } {
  let detectedGroup: string | undefined;
  const cleaned: string[] = [];
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i];
    const mGrp = p.match(/^(?:\[?(?:分组|组|group|category)[:：]\s*([^\]]+)\]?)$/i);
    if (mGrp && !detectedGroup && i >= 2) {
      detectedGroup = mGrp[1].trim();
    } else {
      cleaned.push(p);
    }
  }
  return { group: detectedGroup, cleaned };
}

function assignThreeTokens(record: ParsedRecord, third: string): void {
  if (third.includes('@') && !isLikelyBase32Secret(third)) {
    record.recovery_email = third;
  } else {
    record.two_factor_secret = normalizeSecret(third);
  }
}

function assignSixTokens(record: ParsedRecord, parts: string[]): void {
  record.account_type = TYPE_GOOGLE;
  record.recovery_email = parts[2];
  record.two_factor_secret = normalizeSecret(parts[3]);
  record.reg_year = parts[4];
  record.reg_region = parts[5];
  if (parts.length > 6) {
    record.notes = parts.slice(6).join(' | ');
  }
}

function assignHeuristicTokens(record: ParsedRecord, tokens: string[]): void {
  const extraNotes: string[] = [];
  for (const token of tokens) {
    if (token.includes('@') && !record.recovery_email) {
      record.recovery_email = token;
      record.account_type = TYPE_GOOGLE;
    } else if (isLikelyBase32Secret(token)) {
      const cleaned = normalizeSecret(token);
      if (!record.two_factor_secret) {
        record.two_factor_secret = cleaned;
      } else {
        record.initial_two_factor_secret = record.two_factor_secret;
        record.two_factor_secret = cleaned;
        record.twofa_modified = true;
      }
    } else if (isLikelyYear(token) && !record.reg_year) {
      record.reg_year = token;
      record.account_type = TYPE_GOOGLE;
    } else if (!record.reg_region && token.length <= MAX_REGION_NAME_LENGTH) {
      record.reg_region = token;
    } else {
      extraNotes.push(token);
    }
  }

  if (extraNotes.length > 0) {
    for (let i = 0; i < extraNotes.length; i++) {
      const mGrp = extraNotes[i].match(/^(?:\[?(?:分组|组|group|category)[:：]\s*([^\]]+)\]?)$/i);
      if (mGrp) {
        record.group = mGrp[1].trim();
        extraNotes.splice(i, 1);
        break;
      }
    }
    if (extraNotes.length > 0) {
      record.notes = extraNotes.join(' | ');
    }
  }
}

/**
 * Parse a single delimiter-separated account string line.
 */
export function parseSingleLine(line: string, _defaultYear?: number): ParsedRecord | null {
  line = line.trim();
  if (!line) return null;

  const rawParts = splitTokens(line);
  if (rawParts.length === 0) return null;
  if (rawParts.length === 1 && !rawParts[0].includes('@') && isLikelyBase32Secret(rawParts[0])) {
    return null;
  }

  const { group, cleaned } = extractGroupFromTokens(rawParts);
  const result = defaultRecord();
  result.account_email = cleaned[0] || '';
  result.password = cleaned[1] || '';
  if (group) result.group = group;

  if (result.account_email.toLowerCase().endsWith(GMAIL_DOMAIN)) {
    result.account_type = TYPE_GOOGLE;
  }

  if (cleaned.length === 3) {
    assignThreeTokens(result, cleaned[2]);
    return result;
  }

  if (cleaned.length >= 6) {
    assignSixTokens(result, cleaned);
    return result;
  }

  assignHeuristicTokens(result, cleaned.slice(2));

  if (
    result.account_email.toLowerCase().endsWith(GMAIL_DOMAIN) &&
    (result.recovery_email || result.reg_year || result.reg_region)
  ) {
    result.account_type = TYPE_GOOGLE;
  }

  return result;
}

function stitchBrokenLines(rawLines: string[]): string[] {
  const stitched: string[] = [];
  for (const ln of rawLines) {
    const isStandaloneDate = /^[-|]+\s*(\d{4}|\d{4}[-/.]\d{1,2}[-/.]\d{1,2})\s*$/.test(ln);
    const isNew2fa = /^(?:新2FA|new\s*2fa)\s*[-|]+/i.test(ln);

    if (isStandaloneDate || isNew2fa) {
      stitched.push(ln);
    } else if ((ln.startsWith('---') || ln.startsWith(PIPE_DELIMITER)) && stitched.length > 0) {
      stitched[stitched.length - 1] += ln;
    } else if (
      stitched.length > 0 &&
      (stitched[stitched.length - 1].endsWith('---') || stitched[stitched.length - 1].endsWith(PIPE_DELIMITER))
    ) {
      stitched[stitched.length - 1] += ln;
    } else {
      stitched.push(ln);
    }
  }
  return stitched;
}

function tryApplyDateBlock(ln: string, record: ParsedRecord, defaultYear?: number): boolean {
  // 独立停用日期行 (如 '----1029' 或 '|1029')
  const mDeactOnly = ln.match(/^[-|]+\s*(\d{4}|\d{4}[-/.]\d{1,2}[-/.]\d{1,2})$/);
  if (mDeactOnly && isMmddOrDate(mDeactOnly[1])) {
    record.deactivated_date = normalizeDateStr(mDeactOnly[1], defaultYear);
    return true;
  }

  // 日期起止行 (如 '1021' 或 '1019----1029' 或 '1019|1029')
  const mDates = ln.match(/^(\d{4}|\d{4}[-/.]\d{1,2}[-/.]\d{1,2})(?:\s*[-|]+\s*(\d{4}|\d{4}[-/.]\d{1,2}[-/.]\d{1,2}))?$/);
  if (mDates && isMmddOrDate(mDates[1])) {
    record.purchase_date = normalizeDateStr(mDates[1], defaultYear);
    if (mDates[2] && isMmddOrDate(mDates[2])) {
      record.deactivated_date = normalizeDateStr(mDates[2], defaultYear);
    }
    return true;
  }

  return false;
}

function tryApplyNew2faBlock(ln: string, record: ParsedRecord): boolean {
  const mNew2fa = ln.match(/^(?:新2FA|new\s*2fa)\s*[-|]+\s*(.+)$/i);
  if (mNew2fa) {
    const secret = mNew2fa[1].trim();
    if (isLikelyBase32Secret(secret)) {
      if (!record.initial_two_factor_secret && record.two_factor_secret) {
        record.initial_two_factor_secret = record.two_factor_secret;
      }
      record.two_factor_secret = normalizeSecret(secret);
      record.twofa_modified = true;
    }
    return true;
  }
  return false;
}

/**
 * Parse multiline structured or semi-structured raw account text blocks.
 */
export function parseAccountText(rawText: string, defaultYear?: number): ParsedRecord[] {
  if (!rawText || !rawText.trim()) return [];

  const rawLines = rawText.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  if (rawLines.length === 0) return [];

  const stitched = stitchBrokenLines(rawLines);
  const results: ParsedRecord[] = [];
  let currentRecord: ParsedRecord | null = null;

  for (const ln of stitched) {
    if (/^\d+\.$/.test(ln)) continue; // 跳过纯序号如 1. 2.

    if (currentRecord) {
      if (tryApplyDateBlock(ln, currentRecord, defaultYear)) continue;
      if (tryApplyNew2faBlock(ln, currentRecord)) continue;
    }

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
