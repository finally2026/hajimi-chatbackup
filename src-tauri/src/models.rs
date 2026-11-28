use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSource {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub detected: bool,
    pub enabled: bool,
    pub storage_driver: String,
    pub session_count: usize,
    pub size_bytes: u64,
    pub exclude_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHotDir {
    pub id: String,
    pub path: String,
    pub mode: String, // "realtime" | "scheduled" | "both"
    pub enabled: bool,
    pub exists: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleConfig {
    pub realtime_enabled: bool,
    pub debounce_seconds: u64,
    pub scheduled_enabled: bool,
    pub preset: String, // "every30m" | "every1h" | "daily23" | "custom"
    pub cron_expr: String,
    pub pause_on_low_battery: bool,
    pub catchup_on_wake: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionConfig {
    pub enabled: bool,
    pub salt_b64: String,
    pub passphrase_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteTarget {
    pub id: String,
    pub name: String,
    pub kind: String, // "local" | "webdav" | "s3"
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub username: String,
    pub secret: String,
    pub enabled: bool,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPricing {
    pub model_key: String,
    pub display_name: String,
    pub input_per_1m: f64,
    pub output_per_1m: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub vault_root: String,
    pub redact_secrets: bool,
    pub encryption: EncryptionConfig,
    pub remote_targets: Vec<RemoteTarget>,
    pub enabled_agents: Vec<String>,
    pub custom_dirs: Vec<CustomHotDir>,
    pub schedule: ScheduleConfig,
    pub pricing: Vec<ModelPricing>,
    pub monthly_budget_usd: f64,
    pub monthly_sub_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncActivityLog {
    pub timestamp: String,
    pub trigger: String, // "realtime" | "scheduled" | "manual"
    pub detail: String,
    pub snapshot_id: Option<String>,
    pub success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonStatus {
    pub running: bool,
    pub realtime_enabled: bool,
    pub syncing_now: bool,
    pub watched_paths: usize,
    pub pending_changes: usize,
    pub last_changed_file: Option<String>,
    pub last_auto_sync: Option<String>,
    pub next_scheduled_sync: String,
    pub recent_logs: Vec<SyncActivityLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityReport {
    pub total_blobs: usize,
    pub verified_blobs: usize,
    pub corrupted_blobs: usize,
    pub missing_blobs: usize,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncTargetResult {
    pub target_name: String,
    pub uploaded_files: usize,
    pub skipped_files: usize,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub source_tool: String,
    pub source_label: String,
    pub title: String,
    pub project: String,
    pub updated_at: String,
    pub timestamp_secs: i64,
    pub size_bytes: u64,
    pub path: String,
    pub artifact_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub text: String,
    pub thinking: Option<String>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDetail {
    pub summary: SessionSummary,
    pub artifacts: Vec<String>,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRecord {
    pub snapshot_id: String,
    pub created_at: String,
    pub sources: Vec<String>,
    pub file_count: usize,
    pub raw_bytes: u64,
    pub compressed_bytes: u64,
    pub encrypted: bool,
    pub status: String,
    pub vault_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPoint {
    pub date: String,
    pub primary_m: f64,
    pub secondary_m: f64,
    pub tertiary_m: f64,
    pub total_m: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRankRow {
    pub id: String,
    pub title: String,
    pub source_label: String,
    pub duration_label: String,
    pub share_pct: f64,
    pub tokens_m: f64,
    pub cost_usd: f64,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelUsageRow {
    pub model: String,
    pub tools: String,
    pub input_m: f64,
    pub cache_read_m: f64,
    pub output_m: f64,
    pub share_pct: f64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageAnalytics {
    pub total_tokens_m: f64,
    pub peak_day_tokens_m: f64,
    pub longest_task_label: String,
    pub longest_streak_days: usize,
    pub current_streak_days: usize,
    pub total_cost_usd: f64,
    pub cache_saved_usd: f64,
    pub cache_read_m: f64,
    pub cache_hit_pct: f64,
    pub hourly_tokens_m: Vec<f64>,
    pub period_shares: Vec<f64>,
    pub dot_matrix: Vec<usize>,
    pub daily_history: Vec<DailyPoint>,
    pub session_ranking: Vec<SessionRankRow>,
    pub model_breakdown: Vec<ModelUsageRow>,
    pub scanned_sessions: usize,
}
