use crate::backup::run_incremental_snapshot;
use crate::config::load_config;
use crate::discovery::resolve_agent_path;
use crate::models::DaemonStatus;
use chrono::{Duration, Local};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::time::{sleep, Duration as TokioDuration};

pub struct DaemonState {
    pub status: Arc<Mutex<DaemonStatus>>,
}

impl Default for DaemonState {
    fn default() -> Self {
        Self {
            status: Arc::new(Mutex::new(DaemonStatus {
                running: false,
                watched_paths: 0,
                pending_changes: 0,
                last_auto_sync: None,
                next_scheduled_sync: "计算中...".into(),
            })),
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

pub fn start_background_daemon(status: Arc<Mutex<DaemonStatus>>) {
    let status_watch = Arc::clone(&status);

    // 1. Filesystem Watcher thread (notify)
    std::thread::spawn(move || {
        let cfg = load_config();
        let status_cb = Arc::clone(&status_watch);
        let watcher_res = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if res.is_ok() {
                if let Ok(mut st) = status_cb.lock() {
                    st.pending_changes = st.pending_changes.saturating_add(1);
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
        }

        // Keep watcher alive for the lifetime of the app
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });

    // 2. Scheduled Sync & Debounce Tokio loop
    tauri::async_runtime::spawn(async move {
        let mut elapsed_since_sched = 0u64;
        loop {
            sleep(TokioDuration::from_secs(15)).await;
            elapsed_since_sched += 15;

            let cfg = load_config();
            let interval = preset_interval_secs(&cfg.schedule.preset);
            let next_dt = Local::now() + Duration::seconds((interval.saturating_sub(elapsed_since_sched)) as i64);

            let pending = {
                if let Ok(mut st) = status.lock() {
                    st.next_scheduled_sync = next_dt.format("%H:%M").to_string();
                    st.pending_changes
                } else {
                    0
                }
            };

            let should_run_realtime = cfg.schedule.realtime_enabled && pending > 0;
            let should_run_scheduled = cfg.schedule.scheduled_enabled && elapsed_since_sched >= interval;

            if should_run_realtime || should_run_scheduled {
                if cfg.encryption.enabled {
                    // Encrypted vaults require user passphrase in memory; skip unattended encrypted run unless unlocked
                } else if run_incremental_snapshot(&cfg, None).is_ok() {
                    let _ = crate::sync::sync_all_enabled_targets(&cfg).await;
                    if let Ok(mut st) = status.lock() {
                        st.pending_changes = 0;
                        st.last_auto_sync = Some(Local::now().format("%H:%M:%S").to_string());
                    }
                }
                if should_run_scheduled {
                    elapsed_since_sched = 0;
                }
            }
        }
    });
}
