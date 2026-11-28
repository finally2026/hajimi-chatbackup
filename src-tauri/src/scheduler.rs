use crate::backup::run_incremental_snapshot;
use crate::config::load_config;
use crate::discovery::resolve_agent_path;
use crate::models::{DaemonStatus, SyncActivityLog};
use chrono::{Duration, Local};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::time::{sleep, Duration as TokioDuration};

pub struct DaemonState {
    pub status: Arc<Mutex<DaemonStatus>>,
    pub last_change_instant: Arc<Mutex<Option<Instant>>>,
}

impl Default for DaemonState {
    fn default() -> Self {
        let cfg = load_config();
        Self {
            status: Arc::new(Mutex::new(DaemonStatus {
                running: false,
                realtime_enabled: cfg.schedule.realtime_enabled,
                syncing_now: false,
                watched_paths: 0,
                pending_changes: 0,
                last_changed_file: None,
                last_auto_sync: None,
                next_scheduled_sync: "计算中...".into(),
                recent_logs: Vec::new(),
            })),
            last_change_instant: Arc::new(Mutex::new(None)),
        }
    }
}

fn preset_interval_secs(preset: &str) -> u64 {
    match preset {
        "every30m" => 1800,
        "every1h" => 3600,
        "daily23" => 86400,
        _ => 1800,
    }
}

fn is_noisy_event_path(path: &PathBuf) -> bool {
    let lower = path.to_string_lossy().to_lowercase();
    for pat in [
        "\\cache\\",
        "/cache/",
        "\\log\\",
        "\\logs\\",
        ".tmp",
        ".hajimi-vault",
        "\\crashes\\",
        "\\telemetry\\",
    ] {
        if lower.contains(pat) {
            return true;
        }
    }
    false
}

pub fn push_sync_log(status: &Arc<Mutex<DaemonStatus>>, log: SyncActivityLog) {
    if let Ok(mut st) = status.lock() {
        st.recent_logs.insert(0, log);
        if st.recent_logs.len() > 25 {
            st.recent_logs.truncate(25);
        }
    }
}

pub fn start_background_daemon(
    app: AppHandle,
    status: Arc<Mutex<DaemonStatus>>,
    last_change_instant: Arc<Mutex<Option<Instant>>>,
) {
    let status_watch = Arc::clone(&status);
    let instant_watch = Arc::clone(&last_change_instant);
    let app_watch = app.clone();

    // 1. Real-time Filesystem Watcher thread (notify)
    std::thread::spawn(move || {
        let cfg = load_config();
        let status_cb = Arc::clone(&status_watch);
        let instant_cb = Arc::clone(&instant_watch);
        let app_cb = app_watch.clone();

        let watcher_res = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(ev) = res {
                let valid_path = ev.paths.iter().find(|p| !is_noisy_event_path(p));
                if let Some(p) = valid_path {
                    let short_name = p
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("file")
                        .to_string();
                    if let Ok(mut inst) = instant_cb.lock() {
                        *inst = Some(Instant::now());
                    }
                    if let Ok(mut st) = status_cb.lock() {
                        st.pending_changes = st.pending_changes.saturating_add(1);
                        st.last_changed_file = Some(short_name);
                        let _ = app_cb.emit("realtime-sync-status", st.clone());
                    }
                }
            }
        });

        let mut watcher: RecommendedWatcher = match watcher_res {
            Ok(w) => w,
            Err(_) => return,
        };

        let mut watched = 0usize;
        for id in &cfg.enabled_agents {
            let p = resolve_agent_path(id);
            if p.exists() && watcher.watch(&p, RecursiveMode::Recursive).is_ok() {
                watched += 1;
            }
        }
        for c in &cfg.custom_dirs {
            if c.enabled {
                let p = PathBuf::from(&c.path);
                if p.exists() && watcher.watch(&p, RecursiveMode::Recursive).is_ok() {
                    watched += 1;
                }
            }
        }

        if let Ok(mut st) = status_watch.lock() {
            st.running = true;
            st.watched_paths = watched;
            let _ = app_watch.emit("realtime-sync-status", st.clone());
        }

        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });

    // 2. Real-time Debounce & Scheduled Sync Tokio loop (ticks every 2s for responsive realtime sync)
    tauri::async_runtime::spawn(async move {
        let mut elapsed_since_sched = 0u64;
        loop {
            sleep(TokioDuration::from_secs(2)).await;
            elapsed_since_sched += 2;

            let cfg = load_config();
            let interval = preset_interval_secs(&cfg.schedule.preset);
            let next_dt =
                Local::now() + Duration::seconds((interval.saturating_sub(elapsed_since_sched)) as i64);

            let debounce_secs = cfg.schedule.debounce_seconds.max(3);
            let quiet_elapsed = last_change_instant
                .lock()
                .ok()
                .and_then(|g| g.map(|t| t.elapsed().as_secs()))
                .unwrap_or(0);

            let (pending, changed_file) = {
                if let Ok(mut st) = status.lock() {
                    st.realtime_enabled = cfg.schedule.realtime_enabled;
                    st.next_scheduled_sync = next_dt.format("%H:%M").to_string();
                    (st.pending_changes, st.last_changed_file.clone())
                } else {
                    (0, None)
                }
            };

            let trigger_realtime =
                cfg.schedule.realtime_enabled && pending > 0 && quiet_elapsed >= debounce_secs;
            let trigger_scheduled =
                cfg.schedule.scheduled_enabled && elapsed_since_sched >= interval;

            if trigger_realtime || trigger_scheduled {
                let trigger_kind = if trigger_realtime {
                    "realtime"
                } else {
                    "scheduled"
                };

                if let Ok(mut st) = status.lock() {
                    st.syncing_now = true;
                    let _ = app.emit("realtime-sync-status", st.clone());
                }

                if cfg.encryption.enabled {
                    push_sync_log(
                        &status,
                        SyncActivityLog {
                            timestamp: Local::now().format("%H:%M:%S").to_string(),
                            trigger: trigger_kind.into(),
                            detail: "检测到变更，已开启加密模式（请在界面输入口令执行加密快照）".into(),
                            snapshot_id: None,
                            success: false,
                        },
                    );
                } else {
                    match run_incremental_snapshot(&cfg, None) {
                        Ok(rec) => {
                            let remote_res = crate::sync::sync_all_enabled_targets(&cfg).await;
                            let remote_note = if remote_res.is_empty() {
                                "本地 Vault 已热备".to_string()
                            } else {
                                format!("已同步 {} 个远端目标", remote_res.len())
                            };
                            let src_hint = changed_file
                                .map(|f| format!("变更 {} → ", f))
                                .unwrap_or_default();
                            push_sync_log(
                                &status,
                                SyncActivityLog {
                                    timestamp: Local::now().format("%H:%M:%S").to_string(),
                                    trigger: trigger_kind.into(),
                                    detail: format!(
                                        "{}快照 {} ({} 文件 · {})",
                                        src_hint, rec.snapshot_id, rec.file_count, remote_note
                                    ),
                                    snapshot_id: Some(rec.snapshot_id),
                                    success: true,
                                },
                            );
                        }
                        Err(e) => {
                            push_sync_log(
                                &status,
                                SyncActivityLog {
                                    timestamp: Local::now().format("%H:%M:%S").to_string(),
                                    trigger: trigger_kind.into(),
                                    detail: format!("自动同步失败: {}", e),
                                    snapshot_id: None,
                                    success: false,
                                },
                            );
                        }
                    }
                }

                if let Ok(mut inst) = last_change_instant.lock() {
                    *inst = None;
                }
                if let Ok(mut st) = status.lock() {
                    st.syncing_now = false;
                    st.pending_changes = 0;
                    st.last_auto_sync = Some(Local::now().format("%H:%M:%S").to_string());
                    let _ = app.emit("realtime-sync-status", st.clone());
                    let _ = app.emit("realtime-sync-completed", st.clone());
                }

                if trigger_scheduled {
                    elapsed_since_sched = 0;
                }
            }
        }
    });
}
