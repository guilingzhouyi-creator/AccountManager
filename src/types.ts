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
  created_at: number;
  updated_at: number;
}

export type AccountEntity = GoogleAccount;

export interface VaultStatus {
  is_unlocked: boolean;
  vault_path: string | null;
  account_count: number;
}

export interface TotpResult {
  code: string;
  remaining_seconds: number;
  period: number;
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

export interface SystemProxyInfo {
  enabled: boolean;
  server: string;
}

export interface ProxyEnvironment {
  client_name: string;
  controller_online: boolean;
  system_proxy: SystemProxyInfo;
  ports: ProxyPortInfo[];
  nodes: ProxyNode[];
  active_node: string;
}

export interface LaunchResult {
  ok: boolean;
  profile_dir: string;
  browser_path: string;
  profile_code: string;
  target_url: string;
  error?: string;
}

export type ViewMode = 'compact' | 'full' | 'table';

export interface UsageInfo {
  duration_days: number;
  status_label: string;
  color: string;
}
