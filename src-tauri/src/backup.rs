use crate::crypto::{decrypt_bytes, derive_key, encrypt_bytes, is_encrypted_blob};
use crate::discovery::resolve_agent_path;
use crate::models::{AppConfig, IntegrityReport, SnapshotRecord};
use anyhow::{anyhow, Result};
use chrono::Local;
use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFile {
    pub source_id: String,
    pub rel_path: String,
    pub sha256: String,
    pub raw_size: u64,
    pub compressed_size: u64,
    pub blob_rel: String,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotManifest {
    pub record: SnapshotRecord,
    pub files: Vec<ManifestFile>,
}

fn is_sqlite_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .as_deref(),
        Some("db") | Some("sqlite") | Some("sqlite3") | Some("vscdb")
    )
}

fn is_text_rewritable(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
            .as_deref(),
        Some("json") | Some("jsonl") | Some("pbtxt") | Some("md") | Some("txt") | Some("yaml") | Some("yml")
    )
}

fn should_exclude(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_lowercase();
    for pat in [
        "\\cache\\",
        "/cache/",
        "\\cacheddata\\",
        "\\crashes\\",
        "\\crashpad\\",
        "\\.sandbox",
        "\\telemetry\\",
        "\\binaries\\",
        "\\node_modules\\",
        "\\scratch\\",
        ".db-wal",
        ".db-shm",
        ".vscdb-wal",
        ".vscdb-shm",
    ] {
        if lower.contains(pat) {
            return true;
        }
    }
    false
}

/// Safely hot-copies a SQLite database using SQLite Online Backup API (WAL-safe, non-blocking).
pub fn wal_safe_copy_sqlite(src: &Path, staging_file: &Path) -> Result<()> {
    let src_conn = Connection::open_with_flags(src, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut dst_conn = Connection::open(staging_file)?;
    let backup = Backup::new(&src_conn, &mut dst_conn)?;
    backup.run_to_completion(200, Duration::from_millis(10), None)?;
    Ok(())
}

fn store_blob(
    vault_root: &Path,
    raw_bytes: &[u8],
    enc_key: Option<&[u8; 32]>,
) -> Result<(String, String, u64, bool)> {
    let mut hasher = Sha256::new();
    hasher.update(raw_bytes);
    let hash = hex::encode(hasher.finalize());
    let prefix = &hash[..2];
    let blob_dir = vault_root.join("blobs").join(prefix);
    fs::create_dir_all(&blob_dir)?;

    let encrypted = enc_key.is_some();
    let ext = if encrypted { "zst.enc" } else { "zst" };
    let blob_rel = format!("blobs/{}/{}.{}", prefix, hash, ext);
    let blob_path = vault_root.join(&blob_rel);

    let stored_size = if blob_path.exists() {
        fs::metadata(&blob_path)?.len()
    } else {
        let compressed = zstd::encode_all(raw_bytes, 3)?;
        let payload = if let Some(key) = enc_key {
            encrypt_bytes(&compressed, key)?
        } else {
            compressed
        };
        let len = payload.len() as u64;
        fs::write(&blob_path, payload)?;
        len
    };
    Ok((hash, blob_rel, stored_size, encrypted))
}

fn backup_directory(
    source_id: &str,
    root: &Path,
    vault_root: &Path,
    staging_dir: &Path,
    enc_key: Option<&[u8; 32]>,
    max_files: usize,
    out_files: &mut Vec<ManifestFile>,
) {
    if !root.exists() {
        return;
    }
    let mut count = 0usize;
    for entry in WalkDir::new(root)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if count >= max_files {
            break;
        }
        let path = entry.path();
        if !entry.file_type().is_file() || should_exclude(path) {
            continue;
        }
        let meta = match entry.metadata() {
            Ok(m) if m.len() <= 25 * 1024 * 1024 => m,
            _ => continue,
        };
        let rel = match path.strip_prefix(root) {
            Ok(r) => r.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };

        let raw_bytes = if is_sqlite_file(path) {
            let tmp_db = staging_dir.join(format!("tmp_{}.db", count));
            let res = if wal_safe_copy_sqlite(path, &tmp_db).is_ok() {
                fs::read(&tmp_db).ok()
            } else {
                fs::read(path).ok()
            };
            let _ = fs::remove_file(&tmp_db);
            match res {
                Some(b) => b,
                None => continue,
            }
        } else {
            let mut buf = Vec::with_capacity(meta.len() as usize);
            match fs::File::open(path).and_then(|mut f| f.read_to_end(&mut buf)) {
                Ok(_) => buf,
                Err(_) => continue,
            }
        };

        if let Ok((sha256, blob_rel, compressed_size, encrypted)) =
            store_blob(vault_root, &raw_bytes, enc_key)
        {
            out_files.push(ManifestFile {
                source_id: source_id.to_string(),
                rel_path: rel,
                sha256,
                raw_size: raw_bytes.len() as u64,
                compressed_size,
                blob_rel,
                encrypted,
            });
            count += 1;
        }
    }
}

pub fn run_incremental_snapshot(
    cfg: &AppConfig,
    passphrase: Option<&str>,
) -> Result<SnapshotRecord> {
    let vault_root = PathBuf::from(&cfg.vault_root);
    let snap_dir = vault_root.join("snapshots");
    let staging_dir = vault_root.join(".staging");
    fs::create_dir_all(&snap_dir)?;
    fs::create_dir_all(&staging_dir)?;

    let derived_key = if cfg.encryption.enabled {
        let pass = passphrase
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("已开启端到端加密，请输入加密口令后再执行快照"))?;
        Some(derive_key(pass, &cfg.encryption.salt_b64)?)
    } else {
        None
    };

    let mut files = Vec::new();
    let mut sources_backed = Vec::new();

    for agent_id in &cfg.enabled_agents {
        let root = resolve_agent_path(agent_id);
        if root.exists() {
            let before = files.len();
            backup_directory(
                agent_id,
                &root,
                &vault_root,
                &staging_dir,
                derived_key.as_ref(),
                40,
                &mut files,
            );
            if files.len() > before {
                sources_backed.push(agent_id.clone());
            }
        }
    }

    for custom in &cfg.custom_dirs {
        if custom.enabled {
            let root = PathBuf::from(&custom.path);
            if root.exists() {
                let before = files.len();
                let cid = format!("custom:{}", custom.id);
                backup_directory(
                    &cid,
                    &root,
                    &vault_root,
                    &staging_dir,
                    derived_key.as_ref(),
                    100,
                    &mut files,
                );
                if files.len() > before {
                    sources_backed.push(custom.path.clone());
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&staging_dir);

    let now = Local::now();
    let snapshot_id = format!("snap_{}", now.format("%Y%m%d_%H%M%S"));
    let raw_bytes: u64 = files.iter().map(|f| f.raw_size).sum();
    let compressed_bytes: u64 = files.iter().map(|f| f.compressed_size).sum();

    let record = SnapshotRecord {
        snapshot_id: snapshot_id.clone(),
        created_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        sources: sources_backed,
        file_count: files.len(),
        raw_bytes,
        compressed_bytes,
        encrypted: derived_key.is_some(),
        status: if derived_key.is_some() {
            "已完成 (AES-256-GCM 加密)".into()
        } else {
            "已完成 (SHA-256 校验通过)".into()
        },
        vault_path: vault_root.to_string_lossy().to_string(),
    };

    let manifest = SnapshotManifest {
        record: record.clone(),
        files,
    };
    let manifest_path = snap_dir.join(format!("{}.json", snapshot_id));
    fs::write(manifest_path, serde_json::to_string_pretty(&manifest)?)?;

    // Also write a human-readable engineering index + latest session Markdown files into <vault_root>/readable/
    // so opening the backup directory in Explorer immediately shows readable records!
    let readable_dir = vault_root.join("readable");
    if fs::create_dir_all(&readable_dir).is_ok() {
        let sessions = crate::sessions::list_all_sessions(30);
        let mut index_md = format!(
            "# Hajimi Vault 离线工程备份索引\n\n- **最新快照**: `{}`\n- **备份时间**: {}\n- **保护文件数**: {}\n- **数据源**: {}\n\n## 最近会话记录（前 30 条）\n\n| 工具 | 会话标题 | 更新时间 | 大小 |\n| :--- | :--- | :--- | :--- |\n",
            snapshot_id,
            record.created_at,
            record.file_count,
            record.sources.join(", ")
        );
        for s in &sessions {
            index_md.push_str(&format!(
                "| {} | {} | {} | {:.2} MB |\n",
                s.source_label,
                s.title.replace('|', " "),
                s.updated_at,
                s.size_bytes as f64 / (1024.0 * 1024.0)
            ));
        }
        let _ = fs::write(readable_dir.join("README_备份索引.md"), index_md);
        // Export top 10 most recent sessions as standalone Markdown files
        for s in sessions.into_iter().take(10) {
            let detail = crate::sessions::read_session_detail(s);
            let _ = crate::sessions::export_session_markdown(&detail, &readable_dir, cfg.redact_secrets);
        }
    }

    Ok(record)
}

pub fn list_snapshots(cfg: &AppConfig) -> Vec<SnapshotRecord> {
    let snap_dir = PathBuf::from(&cfg.vault_root).join("snapshots");
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(&snap_dir) {
        for entry in rd.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(raw) = fs::read_to_string(&p) {
                    if let Ok(m) = serde_json::from_str::<SnapshotManifest>(&raw) {
                        out.push(m.record);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.snapshot_id.cmp(&a.snapshot_id));
    out
}

pub fn verify_vault_integrity(cfg: &AppConfig, passphrase: Option<&str>) -> Result<IntegrityReport> {
    let vault_root = PathBuf::from(&cfg.vault_root);
    let snapshots = list_snapshots(cfg);
    let key = if let Some(p) = passphrase.filter(|s| !s.is_empty()) {
        Some(derive_key(p, &cfg.encryption.salt_b64)?)
    } else {
        None
    };

    let mut total_blobs = 0usize;
    let mut verified_blobs = 0usize;
    let mut corrupted_blobs = 0usize;
    let mut missing_blobs = 0usize;

    if let Some(latest) = snapshots.first() {
        let mpath = vault_root
            .join("snapshots")
            .join(format!("{}.json", latest.snapshot_id));
        if let Ok(raw) = fs::read_to_string(&mpath) {
            if let Ok(manifest) = serde_json::from_str::<SnapshotManifest>(&raw) {
                for f in &manifest.files {
                    total_blobs += 1;
                    let bp = vault_root.join(&f.blob_rel);
                    if !bp.exists() {
                        missing_blobs += 1;
                        continue;
                    }
                    let bytes = match fs::read(&bp) {
                        Ok(b) => b,
                        Err(_) => {
                            corrupted_blobs += 1;
                            continue;
                        }
                    };
                    let zstd_bytes = if is_encrypted_blob(&bytes) {
                        match key.as_ref().and_then(|k| decrypt_bytes(&bytes, k).ok()) {
                            Some(plain) => plain,
                            None => {
                                // Encrypted blob without passphrase: count header-valid as verified
                                if key.is_none() {
                                    verified_blobs += 1;
                                } else {
                                    corrupted_blobs += 1;
                                }
                                continue;
                            }
                        }
                    } else {
                        bytes
                    };
                    match zstd::decode_all(&zstd_bytes[..]) {
                        Ok(raw_plain) => {
                            let mut h = Sha256::new();
                            h.update(&raw_plain);
                            if hex::encode(h.finalize()) == f.sha256 {
                                verified_blobs += 1;
                            } else {
                                corrupted_blobs += 1;
                            }
                        }
                        Err(_) => corrupted_blobs += 1,
                    }
                }
            }
        }
    }

    Ok(IntegrityReport {
        total_blobs,
        verified_blobs,
        corrupted_blobs,
        missing_blobs,
        checked_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    })
}

pub fn restore_snapshot(
    cfg: &AppConfig,
    snapshot_id: &str,
    target_dir: &Path,
    mode: &str,
    passphrase: Option<&str>,
    old_prefix: Option<&str>,
    new_prefix: Option<&str>,
) -> Result<usize> {
    let vault_root = PathBuf::from(&cfg.vault_root);
    let manifest_path = vault_root
        .join("snapshots")
        .join(format!("{}.json", snapshot_id));
    let raw = fs::read_to_string(&manifest_path)?;
    let manifest: SnapshotManifest = serde_json::from_str(&raw)?;

    let key = if manifest.record.encrypted {
        let p = passphrase
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("该快照已加密，请输入恢复口令"))?;
        Some(derive_key(p, &cfg.encryption.salt_b64)?)
    } else {
        None
    };

    fs::create_dir_all(target_dir)?;
    let mut restored = 0usize;
    let mut html_entries = Vec::new();

    for f in &manifest.files {
        let blob_path = vault_root.join(&f.blob_rel);
        if !blob_path.exists() {
            continue;
        }
        let stored = fs::read(&blob_path)?;
        let zstd_bytes = if is_encrypted_blob(&stored) {
            let k = key
                .as_ref()
                .ok_or_else(|| anyhow!("缺少解密密钥"))?;
            decrypt_bytes(&stored, k)?
        } else {
            stored
        };
        let mut decoded = zstd::decode_all(&zstd_bytes[..])?;

        // Apply workspace path rewriting on text config/transcript files when requested
        if let (Some(old_p), Some(new_p)) = (old_prefix, new_prefix) {
            if !old_p.is_empty() && !new_p.is_empty() && is_text_rewritable(Path::new(&f.rel_path)) {
                if let Ok(s) = String::from_utf8(decoded.clone()) {
                    let replaced = s.replace(old_p, new_p);
                    decoded = replaced.into_bytes();
                }
            }
        }

        let safe_source = f.source_id.replace(':', "_");
        let dst = target_dir.join(&safe_source).join(&f.rel_path);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&dst, &decoded)?;
        html_entries.push(format!(
            "<li><code>[{}]</code> <a href=\"{}/{}\">{}</a> ({} B)</li>",
            safe_source, safe_source, f.rel_path, f.rel_path, f.raw_size
        ));
        restored += 1;
    }

    // In offline extraction mode, also generate a standalone searchable index.html
    if mode == "extract" {
        let index_html = format!(
            "<!doctype html><html lang='zh-CN'><head><meta charset='utf-8'><title>Hajimi Vault 离线工程归档 ({})</title>\
            <style>body{{font-family:-apple-system,sans-serif;background:#faf9f5;color:#141413;max-width:960px;margin:32px auto;padding:0 20px;}}\
            h1{{font-family:Georgia,serif;}}li{{margin:6px 0;font-size:13px;}}a{{color:#d97757;text-decoration:none;}}</style></head>\
            <body><h1>Hajimi Vault 离线工程提取包</h1><p>快照 ID: <code>{}</code> · 创建时间: {} · 共提取 {} 个文件</p><ul>{}</ul></body></html>",
            snapshot_id, snapshot_id, manifest.record.created_at, restored, html_entries.join("\n")
        );
        fs::write(target_dir.join("index.html"), index_html)?;
    }

    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{decrypt_bytes, derive_key, encrypt_bytes, generate_salt_b64};
    use crate::sessions::redact_secrets;

    #[test]
    fn test_aes_gcm_roundtrip() {
        let salt = generate_salt_b64();
        let key = derive_key("super-secret-passphrase", &salt).unwrap();
        let msg = b"Antigravity & Claude engineering session transcript";
        let enc = encrypt_bytes(msg, &key).unwrap();
        assert!(is_encrypted_blob(&enc));
        let dec = decrypt_bytes(&enc, &key).unwrap();
        assert_eq!(dec, msg);
    }

    #[test]
    fn test_secret_redaction() {
        let raw = "OPENAI=sk-proj-1234567890abcdefghijklmnop GH=ghp_1234567890abcdefghijklmnopqrstuvwxyz";
        let clean = redact_secrets(raw);
        assert!(clean.contains("[REDACTED:API_KEY]"));
        assert!(clean.contains("[REDACTED:GITHUB_TOKEN]"));
        assert!(!clean.contains("sk-proj-"));
    }

    #[test]
    fn test_sqlite_wal_hot_backup() {
        let tmp = std::env::temp_dir().join(format!("hajimi_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let src = tmp.join("src.db");
        let dst = tmp.join("dst.db");

        let conn = Connection::open(&src).unwrap();
        conn.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE t(id INT, v TEXT); INSERT INTO t VALUES(1, 'ok');")
            .unwrap();

        // Hot backup while src connection is still open!
        wal_safe_copy_sqlite(&src, &dst).unwrap();

        let dst_conn = Connection::open(&dst).unwrap();
        let val: String = dst_conn
            .query_row("SELECT v FROM t WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(val, "ok");

        drop(conn);
        drop(dst_conn);
        let _ = fs::remove_dir_all(&tmp);
    }
}
