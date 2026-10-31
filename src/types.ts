export interface GoogleAccount {
  id: string;
  account_email: string;
  account_name: string;
  password: string;
  recovery_email: string;
  recovery_phone: string;
  two_factor_secret: string;
  notes: string;
  created_at: number;
  updated_at: number;
}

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
