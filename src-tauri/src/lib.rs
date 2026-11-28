pub mod analytics;
pub mod backup;
pub mod config;
pub mod crypto;
pub mod discovery;
pub mod models;
pub mod scheduler;
pub mod sessions;
pub mod sync;

use crate::models::{
    AgentSource, AppConfig, DaemonStatus, IntegrityReport, RemoteTarget, SessionDetail,
    SessionSummary, SnapshotRecord, SyncTargetResult, UsageAnalytics,
};
use crate::scheduler::{start_background_daemon, DaemonState};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
fn get_config() -> AppConfig {
    config::load_config()
}

#[tauri::command]
fn save_app_config(cfg: AppConfig) -> Result<AppConfig, String> {
    config::save_config(&cfg).map_err(|e| e.to_string())?;
    Ok(cfg)
}

#[tauri::command]
fn add_custom_hot_dir(path: String, mode: String) -> Result<AppConfig, String> {
    config::add_custom_dir(path, mode).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_custom_hot_dir(id: String) -> Result<AppConfig, String> {
    config::remove_custom_dir(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn add_remote_target(target: RemoteTarget) -> Result<AppConfig, String> {
    config::add_remote_target(target).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_remote_target(id: String) -> Result<AppConfig, String> {
    config::remove_remote_target(&id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn test_remote_target(target: RemoteTarget) -> Result<String, String> {
    sync::test_target_connection(&target)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sync_remote_targets() -> Vec<SyncTargetResult> {
    let cfg = config::load_config();
    sync::sync_all_enabled_targets(&cfg).await
}

#[tauri::command]
fn generate_recovery_key() -> String {
    crypto::generate_recovery_key()
}

#[tauri::command]
fn get_daemon_status(state: State<DaemonState>) -> DaemonStatus {
    state
        .status
        .lock()
        .map(|s| s.clone())
        .unwrap_or(DaemonStatus {
            running: false,
            realtime_enabled: false,
            syncing_now: false,
            watched_paths: 0,
            pending_changes: 0,
            last_changed_file: None,
            last_auto_sync: None,
            next_scheduled_sync: "--".into(),
            recent_logs: vec![],
        })
}

#[tauri::command]
fn toggle_realtime_sync(enabled: bool, state: State<DaemonState>) -> Result<DaemonStatus, String> {
    let mut cfg = config::load_config();
    cfg.schedule.realtime_enabled = enabled;
    config::save_config(&cfg).map_err(|e| e.to_string())?;
    if let Ok(mut st) = state.status.lock() {
        st.realtime_enabled = enabled;
        return Ok(st.clone());
    }
    Err("无法锁定守护进程状态".into())
}

#[tauri::command]
fn discover_all_agents() -> Vec<AgentSource> {
    let cfg = config::load_config();
    discovery::discover_agents(&cfg)
}

#[tauri::command]
fn list_sessions(limit: Option<usize>) -> Vec<SessionSummary> {
    sessions::list_all_sessions(limit.unwrap_or(200))
}

#[tauri::command]
fn get_session_detail(summary: SessionSummary) -> SessionDetail {
    sessions::read_session_detail(summary)
}

#[tauri::command]
fn export_session_md(summary: SessionSummary, output_dir: Option<String>) -> Result<String, String> {
    let cfg = config::load_config();
    let detail = sessions::read_session_detail(summary);
    let out_dir = output_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&cfg.vault_root).join("exports"));
    let file = sessions::export_session_markdown(&detail, &out_dir, cfg.redact_secrets)
        .map_err(|e| e.to_string())?;
    Ok(file.to_string_lossy().to_string())
}

#[tauri::command]
fn run_backup_now(passphrase: Option<String>) -> Result<SnapshotRecord, String> {
    let cfg = config::load_config();
    backup::run_incremental_snapshot(&cfg, passphrase.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_vault_root_and_backup(
    vault_root: String,
    passphrase: Option<String>,
) -> Result<(AppConfig, SnapshotRecord), String> {
    let mut cfg = config::load_config();
    let trimmed = vault_root.trim().to_string();
    if trimmed.is_empty() {
        return Err("备份存放目录不能为空".into());
    }
    cfg.vault_root = trimmed.clone();
    // If this path was previously added as a custom source dir, remove it to avoid self-recursion
    cfg.custom_dirs
        .retain(|d| !d.path.eq_ignore_ascii_case(&trimmed));
    config::save_config(&cfg).map_err(|e| e.to_string())?;
    let rec =
        backup::run_incremental_snapshot(&cfg, passphrase.as_deref()).map_err(|e| e.to_string())?;
    Ok((cfg, rec))
}

#[tauri::command]
fn get_snapshots() -> Vec<SnapshotRecord> {
    let cfg = config::load_config();
    backup::list_snapshots(&cfg)
}

#[tauri::command]
fn verify_vault(passphrase: Option<String>) -> Result<IntegrityReport, String> {
    let cfg = config::load_config();
    backup::verify_vault_integrity(&cfg, passphrase.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn restore_snapshot_to(
    snapshot_id: String,
    target_dir: String,
    mode: Option<String>,
    passphrase: Option<String>,
    old_prefix: Option<String>,
    new_prefix: Option<String>,
) -> Result<usize, String> {
    let cfg = config::load_config();
    backup::restore_snapshot(
        &cfg,
        &snapshot_id,
        &PathBuf::from(target_dir),
        mode.as_deref().unwrap_or("extract"),
        passphrase.as_deref(),
        old_prefix.as_deref(),
        new_prefix.as_deref(),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_usage_analytics() -> UsageAnalytics {
    let cfg = config::load_config();
    let all = sessions::list_all_sessions(600);
    analytics::compute_usage_analytics(&all, &cfg)
}

#[tauri::command]
fn export_usage_csv_report() -> Result<String, String> {
    let cfg = config::load_config();
    let all = sessions::list_all_sessions(600);
    let ana = analytics::compute_usage_analytics(&all, &cfg);
    let out_dir = PathBuf::from(&cfg.vault_root).join("reports");
    let path = analytics::export_usage_csv(&ana, &out_dir).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let daemon_state = DaemonState::default();
    let status_arc = Arc::clone(&daemon_state.status);
    let instant_arc = Arc::clone(&daemon_state.last_change_instant);

    tauri::Builder::default()
        .manage(daemon_state)
        .setup(move |app| {
            start_background_daemon(app.handle().clone(), status_arc, instant_arc);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_app_config,
            add_custom_hot_dir,
            remove_custom_hot_dir,
            add_remote_target,
            remove_remote_target,
            test_remote_target,
            sync_remote_targets,
            generate_recovery_key,
            get_daemon_status,
            toggle_realtime_sync,
            discover_all_agents,
            list_sessions,
            get_session_detail,
            export_session_md,
            run_backup_now,
            set_vault_root_and_backup,
            get_snapshots,
            verify_vault,
            restore_snapshot_to,
            get_usage_analytics,
            export_usage_csv_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hajimi Vault");
}
