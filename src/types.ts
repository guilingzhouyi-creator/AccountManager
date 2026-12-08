/**
 * Module: Global TypeScript Data Model & IPC Interface Contracts
 * File Path: src/types.ts
 * Architecture Role: Presentation Layer Data Contracts & Type Schema
 * Dependencies & Triggers:
 *   - Shared across Vue 3 components, Pinia stores, and API clients.
 *   - Accurately mirrors Rust `models.rs` and `version.rs` serde schemas.
 * Responsibilities:
 *   - Declare strongly-typed interfaces for accounts, vault status, TOTP, and version info.
 *   - Define contracts for browser profiles, proxy nodes, and diagnostic states.
 * Exit Semantics & Design Rationale:
 *   - Type-only module: compiled away at build time with zero runtime overhead.
 *   - Human-Recoverable Operations Protocol:
 *     - Structural typing ensures compatibility when optional fields are missing.
 *   - Agent Quick Reference:
 *     - Core interfaces: `GoogleAccount`, `VaultStatus`, `TotpResult`, `AppVersionInfo`
 */

/**
 * Core account entity representing a single authenticated or stored account.
 */
export interface GoogleAccount {
  id: string;
  account_type: string; // 兼容字段: "General" | "Google" | "ChatGPT" | "Other"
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
  fp_config_json: string;
  proxy_url: string;
  proxy_node: string;
  node_locked: boolean;
  group?: string;
  oauth_authorized?: boolean;
  oauth_authorized_at?: number;
  created_at: number;
  updated_at: number;
}

/**
 * High-level lock and capacity state of the active encrypted vault.
 */
export interface VaultStatus {
  is_unlocked: boolean;
  vault_path: string | null;
  account_count: number;
}

/**
 * Detailed filesystem and encryption metadata for a discovered vault file.
 */
export interface VaultFileMetadata {
  raw_path: string;
  absolute_path: string;
  file_name: string;
  parent_dir: string;
  exists: boolean;
  is_file: boolean;
  size_bytes: number;
  formatted_size: string;
  modified_at: string | null;
  is_valid_vault: boolean;
  is_dir_writable: boolean;
}

/**
 * TOTP verification result payload containing dynamic 6-digit code and countdown.
 */
export interface TotpResult {
  code: string;
  remaining_seconds: number;
  period: number;
}

/**
 * Semantic version and runtime capability metadata of the application.
 */
export interface AppVersionInfo {
  version: string;
  formatted_version: string;
  git_hash: string;
  build_time: string;
  platform: string;
  platform_suffix: string;
  container_version: number;
  vault_schema_version: number;
  capabilities: string[];
}

/**
 * Dedicated inbound listening port details for proxy routing.
 */
export interface ProxyPortInfo {
  port: number;
  url: string;
  label: string;
  bound_group: string;
}

/**
 * Remote egress proxy node descriptors.
 */
export interface ProxyNode {
  name: string;
  node_type: string;
  region: string;
  delay?: number | null;
}

/**
 * Detected local proxy client software instance (e.g. Clash, v2rayN).
 */
export interface DetectedClientInfo {
  id: string;
  name: string;
  category: string;
  is_running: boolean;
  config_found: boolean;
  matched_processes: string[];
}

/**
 * Operating system global proxy configuration status.
 */
export interface SystemProxyInfo {
  enabled: boolean;
  server: string;
  pac_url?: string | null;
}

/**
 * Resolved GeoIP timezone & language profile matching proxy egress.
 */
export interface GeoProfile {
  timezone: string;
  lang_code: string;
  locale: string;
  languages: string[];
  accept_languages: string;
}

/**
 * Comprehensive proxy environment overview spanning controller, ports, and nodes.
 */
export interface ProxyEnvironment {
  client_name: string;
  controller_online: boolean;
  system_proxy: SystemProxyInfo;
  ports: ProxyPortInfo[];
  nodes: ProxyNode[];
  active_node: string;
  detected_clients?: DetectedClientInfo[];
}

/**
 * Execution outcome from launching an isolated fingerprint browser session.
 */
export interface LaunchResult {
  ok: boolean;
  profile_dir: string;
  browser_path: string;
  profile_code: string;
  target_url: string;
  error?: string;
  warning?: string;
  effective_proxy_url?: string;
  effective_proxy_node?: string;
  proxy_rebound?: boolean;
}

/**
 * UI layout representation mode for the account list view.
 */
export type ViewMode = 'compact' | 'full' | 'table';

/**
 * Sorting strategy modes supported by the account list view.
 */
export type SortMode =
  | 'group'
  | 'name_asc'
  | 'name_desc'
  | 'email_asc'
  | 'email_desc'
  | 'time_desc'
  | 'time_asc'
  | 'status'
  | 'oauth_unauth_first';

/**
 * Account usage lifecycle metrics (active duration and visual status).
 */
export interface UsageInfo {
  duration_days: number;
  status_label: string;
  color: string;
}

/**
 * Structured event line persisted in `events.jsonl` for agent parsing.
 */
export interface LogEventRecord {
  ts: string;
  level: string;
  session: string;
  pid: number;
  tid: number;
  subsystem: string;
  src: string;
  msg: string;
}

/**
 * Automated diagnostic anomaly detected across runtime subsystems.
 */
export interface DiagnosticAnomaly {
  severity: 'critical' | 'warning' | 'info' | string;
  code: string;
  subsystem: string;
  message: string;
  hint: string;
}

/**
 * Schema `"gam-agent-diagnostics/v1"` structured diagnostic snapshot.
 */
export interface AgentDiagnosticReport {
  schema: string;
  generated_at: string;
  session_id: string;
  version: {
    version: string;
    formatted_version: string;
    git_hash: string;
    build_time: string;
    platform: string;
    vault_schema_version: number;
    container_version: number;
  };
  system: {
    os: string;
    arch: string;
    pid: number;
    session_id: string;
    app_home_dir: string;
    min_log_level: string;
  };
  browser: {
    detected_chromium_path: string | null;
    system_default_browser: string | null;
    active_sessions_count: number;
    active_sessions: Array<{
      account_id: string;
      account_email: string;
      pid: number;
      proxy_port: number | null;
      proxy_node: string;
      launch_time: number;
    }>;
  };
  proxy: {
    client_name: string;
    controller_online: boolean;
    system_proxy_enabled: boolean;
    system_proxy_server: string;
    system_proxy_pac_url: string | null;
    ports: ProxyPortInfo[];
    active_node: string;
    nodes_count: number;
    detected_clients: DetectedClientInfo[];
  };
  shim: {
    agy_studio_running: boolean;
    hijack_active_file_exists: boolean;
    hijack_active_state: Record<string, unknown> | null;
    has_pending_oauth: boolean;
    pending_oauth_url: string | null;
  };
  storage: {
    default_vault_path: string;
    default_vault_exists: boolean;
    discovered_vault_count: number;
    log_file_path: string;
    log_size_bytes: number;
    events_file_path: string;
    events_size_bytes: number;
    crash_log_path: string;
    has_crash_log: boolean;
  };
  anomalies: DiagnosticAnomaly[];
  recent_errors: string[];
  recent_warnings: string[];
  recent_events: LogEventRecord[];
}

export type AccountRecord = GoogleAccount;

export interface LogStats {
  path: string;
  size_bytes: number;
  size_mb: string;
  exists: boolean;
  events_path?: string;
  events_size_bytes?: number;
  total_dir_bytes?: number;
  total_dir_mb?: string;
  archive_count?: number;
  compressed_count?: number;
  suppressed_duplicates?: number;
  max_log_size_bytes?: number;
  max_total_bytes?: number;
  retention_days?: number;
}

export interface LogMaintenanceReport {
  flushed_coalesced: boolean;
  compressed_files: number;
  saved_bytes: number;
  deleted_stale_files: number;
  total_dir_bytes: number;
  archive_count: number;
  compressed_count: number;
}
