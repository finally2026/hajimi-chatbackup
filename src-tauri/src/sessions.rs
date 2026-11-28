use crate::discovery::resolve_agent_path;
use crate::models::{ChatMessage, SessionDetail, SessionSummary};
use chrono::{DateTime, Local};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

fn fmt_system_time(st: std::time::SystemTime) -> (String, i64) {
    let dt: DateTime<Local> = st.into();
    let secs = st
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (dt.format("%Y-%m-%d %H:%M").to_string(), secs)
}

fn parse_pbtxt_title(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let re = Regex::new(r#"title\s*:\s*"([^"]+)""#).ok()?;
    let caps = re.captures(&raw)?;
    let t = caps.get(1)?.as_str().trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

pub fn list_all_sessions(limit: usize) -> Vec<SessionSummary> {
    let mut out = Vec::new();

    // 1. Antigravity real sessions
    let agy_root = resolve_agent_path("antigravity");
    let conv_dir = agy_root.join("conversations");
    let annot_dir = agy_root.join("annotations");
    let brain_dir = agy_root.join("brain");
    if conv_dir.exists() {
        if let Ok(rd) = fs::read_dir(&conv_dir) {
            for entry in rd.filter_map(|e| e.ok()) {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) != Some("db") {
                    continue;
                }
                let uuid = match p.file_stem().and_then(|s| s.to_str()) {
                    Some(u) => u.to_string(),
                    None => continue,
                };
                let meta = match entry.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                let (updated_at, timestamp_secs) = meta
                    .modified()
                    .map(fmt_system_time)
                    .unwrap_or_else(|_| ("未知".into(), 0));
                let title = parse_pbtxt_title(&annot_dir.join(format!("{}.pbtxt", uuid)))
                    .unwrap_or_else(|| format!("Antigravity 会话 {}", &uuid[..8.min(uuid.len())]));
                let b_dir = brain_dir.join(&uuid);
                let artifact_count = fs::read_dir(&b_dir)
                    .map(|r| {
                        r.filter_map(|e| e.ok())
                            .filter(|e| e.file_type().map(|ft| ft.is_file()).unwrap_or(false))
                            .count()
                    })
                    .unwrap_or(0);
                out.push(SessionSummary {
                    id: format!("antigravity:{}", uuid),
                    source_tool: "antigravity".into(),
                    source_label: "Antigravity".into(),
                    title,
                    project: "antigravity-workspace".into(),
                    updated_at,
                    timestamp_secs,
                    size_bytes: meta.len(),
                    path: b_dir.to_string_lossy().to_string(),
                    artifact_count,
                });
            }
        }
    }

    // 2. Claude Code JSONL sessions
    let claude_root = resolve_agent_path("claude");
    for sub in ["projects", "sessions"] {
        let dir = claude_root.join(sub);
        if dir.exists() {
            for entry in WalkDir::new(&dir)
                .max_depth(3)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                    continue;
                }
                if let Ok(meta) = entry.metadata() {
                    let (updated_at, timestamp_secs) = meta
                        .modified()
                        .map(fmt_system_time)
                        .unwrap_or_else(|_| ("未知".into(), 0));
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("session");
                    let parent = p
                        .parent()
                        .and_then(|pp| pp.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("claude-project");
                    out.push(SessionSummary {
                        id: format!("claude:{}", stem),
                        source_tool: "claude".into(),
                        source_label: "Claude Code".into(),
                        title: format!("Claude 会话 · {}", &stem[..12.min(stem.len())]),
                        project: parent.to_string(),
                        updated_at,
                        timestamp_secs,
                        size_bytes: meta.len(),
                        path: p.to_string_lossy().to_string(),
                        artifact_count: 0,
                    });
                }
            }
        }
    }

    // 3. Codex JSONL sessions
    let codex_dir = resolve_agent_path("codex").join("sessions");
    if codex_dir.exists() {
        for entry in WalkDir::new(&codex_dir)
            .max_depth(4)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let (updated_at, timestamp_secs) = meta
                    .modified()
                    .map(fmt_system_time)
                    .unwrap_or_else(|_| ("未知".into(), 0));
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("codex");
                out.push(SessionSummary {
                    id: format!("codex:{}", stem),
                    source_tool: "codex".into(),
                    source_label: "OpenAI Codex".into(),
                    title: format!("Codex 会话 · {}", &stem[..16.min(stem.len())]),
                    project: "codex-cli".into(),
                    updated_at,
                    timestamp_secs,
                    size_bytes: meta.len(),
                    path: p.to_string_lossy().to_string(),
                    artifact_count: 0,
                });
            }
        }
    }

    // 4. OpenCode SQLite sessions
    let oc_db = resolve_agent_path("opencode").join("opencode.db");
    if oc_db.exists() {
        if let Ok(conn) = rusqlite::Connection::open_with_flags(
            &oc_db,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) {
            if let Ok(mut stmt) =
                conn.prepare("SELECT id, title, time_updated FROM session ORDER BY time_updated DESC LIMIT 60")
            {
                if let Ok(rows) = stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?.unwrap_or_else(|| "OpenCode 会话".into()),
                        row.get::<_, i64>(2).unwrap_or(0),
                    ))
                }) {
                    for r in rows.filter_map(|x| x.ok()) {
                        let ts_secs = if r.2 > 10_000_000_000 { r.2 / 1000 } else { r.2 };
                        let dt = DateTime::from_timestamp(ts_secs, 0)
                            .map(|d| d.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| "未知".into());
                        out.push(SessionSummary {
                            id: format!("opencode:{}", r.0),
                            source_tool: "opencode".into(),
                            source_label: "OpenCode".into(),
                            title: r.1,
                            project: "opencode".into(),
                            updated_at: dt,
                            timestamp_secs: ts_secs,
                            size_bytes: 256 * 1024,
                            path: oc_db.to_string_lossy().to_string(),
                            artifact_count: 0,
                        });
                    }
                }
            }
        }
    }

    out.sort_by(|a, b| b.timestamp_secs.cmp(&a.timestamp_secs));
    out.truncate(limit);
    out
}

pub fn read_session_detail(summary: SessionSummary) -> SessionDetail {
    let mut artifacts = Vec::new();
    let mut messages = Vec::new();
    let p = PathBuf::from(&summary.path);

    if summary.source_tool == "antigravity" && p.is_dir() {
        if let Ok(rd) = fs::read_dir(&p) {
            for e in rd.filter_map(|x| x.ok()) {
                if e.file_type().map(|ft| ft.is_file()).unwrap_or(false) {
                    if let Some(name) = e.file_name().to_str() {
                        artifacts.push(name.to_string());
                    }
                }
            }
        }
        let transcript = p.join(".system_generated").join("logs").join("transcript.jsonl");
        if let Ok(content) = fs::read_to_string(&transcript) {
            for line in content.lines().take(60) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    let role = v
                        .get("role")
                        .or_else(|| v.get("type"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("event")
                        .to_string();
                    let text = v
                        .get("text")
                        .or_else(|| v.get("content"))
                        .or_else(|| v.get("message"))
                        .map(|x| {
                            if let Some(s) = x.as_str() {
                                s.to_string()
                            } else {
                                x.to_string()
                            }
                        })
                        .unwrap_or_default();
                    if !text.trim().is_empty() {
                        let clipped: String = text.chars().take(1200).collect();
                        messages.push(ChatMessage {
                            role,
                            text: clipped,
                            thinking: None,
                            timestamp: summary.updated_at.clone(),
                        });
                    }
                }
            }
        }
    } else if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("jsonl") {
        if let Ok(content) = fs::read_to_string(&p) {
            for line in content.lines().take(50) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    let role = v
                        .get("type")
                        .or_else(|| v.get("role"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("message")
                        .to_string();
                    let text = v
                        .get("message")
                        .and_then(|m| m.get("content"))
                        .or_else(|| v.get("content"))
                        .or_else(|| v.get("text"))
                        .map(|x| {
                            if let Some(s) = x.as_str() {
                                s.to_string()
                            } else {
                                x.to_string()
                            }
                        })
                        .unwrap_or_default();
                    if !text.trim().is_empty() {
                        let clipped: String = text.chars().take(1200).collect();
                        messages.push(ChatMessage {
                            role,
                            text: clipped,
                            thinking: None,
                            timestamp: summary.updated_at.clone(),
                        });
                    }
                }
            }
        }
    }

    if messages.is_empty() {
        messages.push(ChatMessage {
            role: "system".into(),
            text: format!(
                "已定位本地会话资产：{}（大小 {:.2} MB）。支持一键导出 Markdown 工程归档或执行 WAL 安全快照。",
                summary.path,
                summary.size_bytes as f64 / (1024.0 * 1024.0)
            ),
            thinking: None,
            timestamp: summary.updated_at.clone(),
        });
    }

    SessionDetail {
        summary,
        artifacts,
        messages,
    }
}

pub fn redact_secrets(input: &str) -> String {
    let patterns = [
        (r"sk-[A-Za-z0-9_-]{20,}", "[REDACTED:API_KEY]"),
        (r"ghp_[A-Za-z0-9]{30,}", "[REDACTED:GITHUB_TOKEN]"),
        (r"AIza[0-9A-Za-z\-_]{30,}", "[REDACTED:GOOGLE_API_KEY]"),
        (
            r"-----BEGIN [A-Z ]+ PRIVATE KEY-----[\s\S]*?-----END [A-Z ]+ PRIVATE KEY-----",
            "[REDACTED:PRIVATE_KEY]",
        ),
    ];
    let mut out = input.to_string();
    for (pat, rep) in patterns {
        if let Ok(re) = Regex::new(pat) {
            out = re.replace_all(&out, rep).to_string();
        }
    }
    out
}

pub fn export_session_markdown(detail: &SessionDetail, output_dir: &Path, redact: bool) -> anyhow::Result<PathBuf> {
    fs::create_dir_all(output_dir)?;
    let safe_name: String = detail
        .summary
        .title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(48)
        .collect();
    let out_file = output_dir.join(format!("{}_{}.md", detail.summary.source_tool, safe_name));

    let mut md = format!(
        "# {}\n\n- **来源工具**: {}\n- **会话 ID**: `{}`\n- **更新时间**: {}\n- **原始路径**: `{}`\n\n---\n\n",
        detail.summary.title,
        detail.summary.source_label,
        detail.summary.id,
        detail.summary.updated_at,
        detail.summary.path
    );
    if !detail.artifacts.is_empty() {
        md.push_str("## 归档产物 (Artifacts)\n\n");
        for a in &detail.artifacts {
            md.push_str(&format!("- `{}`\n", a));
        }
        md.push_str("\n---\n\n");
    }
    for m in &detail.messages {
        md.push_str(&format!("### {} ({})\n\n{}\n\n", m.role, m.timestamp, m.text));
    }
    if redact {
        md = redact_secrets(&md);
    }
    fs::write(&out_file, md)?;
    Ok(out_file)
}
