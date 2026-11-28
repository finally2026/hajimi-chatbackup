use crate::models::{AgentSource, AppConfig};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

struct AgentSpec {
    id: &'static str,
    name: &'static str,
    storage_driver: &'static str,
    excludes: &'static [&'static str],
}

const SPECS: &[AgentSpec] = &[
    AgentSpec {
        id: "antigravity",
        name: "Antigravity",
        storage_driver: "SQLite WAL + Brain",
        excludes: &["cache", "crashes", "log", "bin", "scratch"],
    },
    AgentSpec {
        id: "cursor",
        name: "Cursor",
        storage_driver: "VSCDB (SQLite WAL)",
        excludes: &["Cache", "CachedData", "logs", "Crashpad"],
    },
    AgentSpec {
        id: "opencode",
        name: "OpenCode",
        storage_driver: "SQLite (opencode.db)",
        excludes: &["log", "cache", "tmp"],
    },
    AgentSpec {
        id: "claude",
        name: "Claude Code",
        storage_driver: "JSONL Stream",
        excludes: &["cache", "telemetry"],
    },
    AgentSpec {
        id: "codex",
        name: "OpenAI Codex",
        storage_driver: "JSONL Stream",
        excludes: &[".sandbox", ".sandbox-bin", "cache", ".tmp"],
    },
    AgentSpec {
        id: "vscode",
        name: "VS Code (Copilot / Cline)",
        storage_driver: "VSCDB + JSON",
        excludes: &["Cache", "CachedData", "logs"],
    },
    AgentSpec {
        id: "workbuddy",
        name: "WorkBuddy",
        storage_driver: "Blobs + Index",
        excludes: &["cache", "binaries", "appearance-resources"],
    },
    AgentSpec {
        id: "codebuddy",
        name: "CodeBuddy",
        storage_driver: "Sessions + Storage",
        excludes: &["logs", "diagnostics"],
    },
    AgentSpec {
        id: "trae",
        name: "Trae IDE",
        storage_driver: "VSCDB (SQLite WAL)",
        excludes: &["Cache", "Crashpad", "logs"],
    },
    AgentSpec {
        id: "minicode",
        name: "MiniCode",
        storage_driver: "JSONL Stream",
        excludes: &["cache", "tmp"],
    },
    AgentSpec {
        id: "deepseek_harness",
        name: "DeepSeek Harness",
        storage_driver: "Zstd-JSONL",
        excludes: &["cache", "tmp"],
    },
    AgentSpec {
        id: "generic_harness",
        name: "通用 Agent Harness",
        storage_driver: "Auto-Sniff",
        excludes: &["node_modules", "cache", "sandbox"],
    },
];

pub fn resolve_agent_path(id: &str) -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let config_dir = dirs::config_dir().unwrap_or_else(|| home.clone());
    match id {
        "antigravity" => home.join(".gemini").join("antigravity"),
        "cursor" => config_dir.join("Cursor").join("User"),
        "opencode" => {
            let p1 = home.join(".local").join("share").join("opencode");
            if p1.exists() {
                p1
            } else {
                config_dir.join("opencode")
            }
        }
        "claude" => home.join(".claude"),
        "codex" => home.join(".codex"),
        "vscode" => config_dir.join("Code").join("User").join("workspaceStorage"),
        "workbuddy" => home.join(".workbuddy"),
        "codebuddy" => home.join(".codebuddy"),
        "trae" => config_dir.join("Trae").join("User").join("workspaceStorage"),
        "minicode" => home.join(".mini-code"),
        "deepseek_harness" => home.join(".dsh"),
        "generic_harness" => home.join(".harness"),
        _ => home.join(format!(".{}", id)),
    }
}

pub fn dir_size_fast(root: &Path, max_entries: usize) -> u64 {
    let mut total = 0u64;
    for (idx, entry) in WalkDir::new(root)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
        .enumerate()
    {
        if idx >= max_entries {
            break;
        }
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn estimate_session_count(id: &str, root: &Path) -> usize {
    if !root.exists() {
        return 0;
    }
    match id {
        "antigravity" => fs::read_dir(root.join("conversations"))
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("db"))
                    .count()
            })
            .unwrap_or(0),
        "claude" => count_files_with_ext(&root.join("projects"), "jsonl")
            + count_files_with_ext(&root.join("sessions"), "jsonl"),
        "codex" => count_files_with_ext(&root.join("sessions"), "jsonl"),
        "opencode" => {
            let db = root.join("opencode.db");
            if db.exists() {
                if let Ok(conn) = rusqlite::Connection::open_with_flags(
                    &db,
                    rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                ) {
                    if let Ok(cnt) =
                        conn.query_row("SELECT COUNT(*) FROM session", [], |r| r.get::<_, i64>(0))
                    {
                        return cnt.max(0) as usize;
                    }
                }
                1
            } else {
                count_files_with_ext(&root.join("storage"), "json")
            }
        }
        "cursor" | "vscode" | "trae" => {
            let ws = if root.ends_with("workspaceStorage") {
                root.to_path_buf()
            } else {
                root.join("workspaceStorage")
            };
            fs::read_dir(ws)
                .map(|rd| rd.filter_map(|e| e.ok()).count())
                .unwrap_or(0)
        }
        "workbuddy" => fs::read_dir(root.join("artifact-index"))
            .map(|rd| rd.filter_map(|e| e.ok()).count())
            .unwrap_or(0),
        "codebuddy" => fs::read_dir(root.join("sessions"))
            .map(|rd| rd.filter_map(|e| e.ok()).count())
            .unwrap_or(0),
        "minicode" => count_files_with_ext(&root.join("projects"), "jsonl"),
        "deepseek_harness" => count_files_with_ext(&root.join("sessions"), "zstd"),
        _ => fs::read_dir(root)
            .map(|rd| rd.filter_map(|e| e.ok()).count())
            .unwrap_or(0),
    }
}

fn count_files_with_ext(root: &Path, ext: &str) -> usize {
    if !root.exists() {
        return 0;
    }
    WalkDir::new(root)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.path().extension().and_then(|s| s.to_str()) == Some(ext))
        .count()
}

pub fn discover_agents(cfg: &AppConfig) -> Vec<AgentSource> {
    SPECS
        .iter()
        .map(|spec| {
            let root = resolve_agent_path(spec.id);
            let detected = root.exists();
            let session_count = if detected {
                estimate_session_count(spec.id, &root)
            } else {
                0
            };
            let size_bytes = if detected {
                dir_size_fast(&root, 2500)
            } else {
                0
            };
            AgentSource {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                root_path: root.to_string_lossy().to_string(),
                detected,
                enabled: cfg.enabled_agents.iter().any(|a| a == spec.id),
                storage_driver: spec.storage_driver.to_string(),
                session_count,
                size_bytes,
                exclude_patterns: spec.excludes.iter().map(|s| s.to_string()).collect(),
            }
        })
        .collect()
}
