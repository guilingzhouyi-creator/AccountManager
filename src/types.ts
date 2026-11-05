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

export interface GoogleAccount {
  id: string;
  account_type: string; // "Google" | "ChatGPT" | "Other"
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

export type AccountEntity = GoogleAccount;

export interface VaultStatus {
  is_unlocked: boolean;
  vault_path: string | null;
  account_count: number;
}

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

export interface TotpResult {
  code: string;
  remaining_seconds: number;
  period: number;
}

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

export interface ProxyPortInfo {
  port: number;
  url: string;
  label: string;
  bound_group: string;
}

export interface ProxyNode {
  name: string;
  node_type: string;
  region: string;
  delay?: number | null;
}

export interface DetectedClientInfo {
  id: string;
  name: string;
  category: string;
  is_running: boolean;
  config_found: boolean;
  matched_processes: string[];
}

export interface SystemProxyInfo {
  enabled: boolean;
  server: string;
  pac_url?: string | null;
}

export interface ProxyEnvironment {
  client_name: string;
  controller_online: boolean;
  system_proxy: SystemProxyInfo;
  ports: ProxyPortInfo[];
  nodes: ProxyNode[];
  active_node: string;
  detected_clients?: DetectedClientInfo[];
}

export interface LaunchResult {
  ok: boolean;
  profile_dir: string;
  browser_path: string;
  profile_code: string;
  target_url: string;
  error?: string;
  warning?: string;
}

export type ViewMode = 'compact' | 'full' | 'table';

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

export interface UsageInfo {
  duration_days: number;
  status_label: string;
  color: string;
}
