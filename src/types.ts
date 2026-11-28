export interface AgentSource {
  id: string;
  name: string;
  root_path: string;
  detected: boolean;
  enabled: boolean;
  storage_driver: string;
  session_count: number;
  size_bytes: number;
  exclude_patterns: string[];
}

export interface CustomHotDir {
  id: string;
  path: string;
  mode: string;
  enabled: boolean;
  exists: boolean;
  size_bytes: number;
}

export interface ScheduleConfig {
  realtime_enabled: boolean;
  debounce_seconds: number;
  scheduled_enabled: boolean;
  preset: string;
  cron_expr: string;
  pause_on_low_battery: boolean;
  catchup_on_wake: boolean;
}

export interface EncryptionConfig {
  enabled: boolean;
  salt_b64: string;
  passphrase_hint: string;
}

export interface RemoteTarget {
  id: string;
  name: string;
  kind: "local" | "webdav" | "s3";
  endpoint: string;
  bucket: string;
  region: string;
  username: string;
  secret: string;
  enabled: boolean;
  last_synced_at?: string | null;
}

export interface ModelPricing {
  model_key: string;
  display_name: string;
  input_per_1m: number;
  output_per_1m: number;
}

export interface AppConfig {
  vault_root: string;
  redact_secrets: boolean;
  encryption: EncryptionConfig;
  remote_targets: RemoteTarget[];
  enabled_agents: string[];
  custom_dirs: CustomHotDir[];
  schedule: ScheduleConfig;
  pricing: ModelPricing[];
  monthly_budget_usd: number;
  monthly_sub_usd: number;
}

export interface SyncActivityLog {
  timestamp: string;
  trigger: string;
  detail: string;
  snapshot_id?: string | null;
  success: boolean;
}

export interface DaemonStatus {
  running: boolean;
  realtime_enabled: boolean;
  syncing_now: boolean;
  watched_paths: number;
  pending_changes: number;
  last_changed_file?: string | null;
  last_auto_sync?: string | null;
  next_scheduled_sync: string;
  recent_logs: SyncActivityLog[];
}

export interface IntegrityReport {
  total_blobs: number;
  verified_blobs: number;
  corrupted_blobs: number;
  missing_blobs: number;
  checked_at: string;
}

export interface SyncTargetResult {
  target_name: string;
  uploaded_files: number;
  skipped_files: number;
  success: boolean;
  message: string;
}

export interface SessionSummary {
  id: string;
  source_tool: string;
  source_label: string;
  title: string;
  project: string;
  updated_at: string;
  timestamp_secs: number;
  size_bytes: number;
  path: string;
  artifact_count: number;
}

export interface ChatMessage {
  role: string;
  text: string;
  thinking?: string | null;
  timestamp: string;
}

export interface SessionDetail {
  summary: SessionSummary;
  artifacts: string[];
  messages: ChatMessage[];
}

export interface SnapshotRecord {
  snapshot_id: string;
  created_at: string;
  sources: string[];
  file_count: number;
  raw_bytes: number;
  compressed_bytes: number;
  encrypted: boolean;
  status: string;
  vault_path: string;
}

export interface DailyPoint {
  date: string;
  primary_m: number;
  secondary_m: number;
  tertiary_m: number;
  total_m: number;
}

export interface SessionRankRow {
  id: string;
  title: string;
  source_label: string;
  duration_label: string;
  share_pct: number;
  tokens_m: number;
  cost_usd: number;
  detail: string;
}

export interface ModelUsageRow {
  model: string;
  tools: string;
  input_m: number;
  cache_read_m: number;
  output_m: number;
  share_pct: number;
  cost_usd: number;
}

export interface UsageAnalytics {
  total_tokens_m: number;
  peak_day_tokens_m: number;
  longest_task_label: string;
  longest_streak_days: number;
  current_streak_days: number;
  total_cost_usd: number;
  cache_saved_usd: number;
  cache_read_m: number;
  cache_hit_pct: number;
  hourly_tokens_m: number[];
  period_shares: number[];
  dot_matrix: number[];
  daily_history: DailyPoint[];
  session_ranking: SessionRankRow[];
  model_breakdown: ModelUsageRow[];
  scanned_sessions: number;
}
