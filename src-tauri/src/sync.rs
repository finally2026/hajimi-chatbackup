use crate::models::{AppConfig, RemoteTarget, SyncTargetResult};
use anyhow::{anyhow, Result};
use chrono::Utc;
use hmac::{Hmac, Mac};
use reqwest::Client;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

type HmacSha256 = Hmac<Sha256>;

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC key");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

pub async fn test_target_connection(target: &RemoteTarget) -> Result<String> {
    match target.kind.as_str() {
        "local" => {
            let p = Path::new(&target.endpoint);
            if p.exists() {
                Ok(format!("本地/外置盘路径可访问：{}", target.endpoint))
            } else {
                fs::create_dir_all(p)?;
                Ok(format!("已创建本地同步目录：{}", target.endpoint))
            }
        }
        "webdav" => {
            let client = Client::builder().timeout(std::time::Duration::from_secs(10)).build()?;
            let mut req = client.request(reqwest::Method::from_bytes(b"OPTIONS")?, &target.endpoint);
            if !target.username.is_empty() {
                req = req.basic_auth(&target.username, Some(&target.secret));
            }
            let resp = req.send().await?;
            if resp.status().is_success() || resp.status().as_u16() == 207 {
                Ok(format!("WebDAV 连接正常 (HTTP {})", resp.status().as_u16()))
            } else {
                Err(anyhow!("WebDAV 响应异常: HTTP {}", resp.status().as_u16()))
            }
        }
        "s3" => {
            let client = Client::builder().timeout(std::time::Duration::from_secs(10)).build()?;
            let url = format!("{}/{}", target.endpoint.trim_end_matches('/'), target.bucket);
            let resp = client.head(&url).send().await?;
            let code = resp.status().as_u16();
            if code < 500 {
                Ok(format!("S3/R2 端点可达 (HTTP {})", code))
            } else {
                Err(anyhow!("S3/R2 端点不可用: HTTP {}", code))
            }
        }
        _ => Err(anyhow!("未知目标类型: {}", target.kind)),
    }
}

async fn upload_s3_object(
    client: &Client,
    target: &RemoteTarget,
    rel_key: &str,
    body: Vec<u8>,
) -> Result<()> {
    let region = if target.region.is_empty() {
        "auto"
    } else {
        target.region.as_str()
    };
    let endpoint = target.endpoint.trim_end_matches('/');
    let host = endpoint
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let canonical_uri = format!("/{}/{}", target.bucket, rel_key.trim_start_matches('/'));
    let url = format!("{}{}", endpoint, canonical_uri);

    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = now.format("%Y%m%d").to_string();
    let payload_hash = sha256_hex(&body);

    let canonical_headers = format!(
        "host:{}\nx-amz-content-sha256:{}\nx-amz-date:{}\n",
        host, payload_hash, amz_date
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "PUT\n{}\n\n{}\n{}\n{}",
        canonical_uri, canonical_headers, signed_headers, payload_hash
    );

    let credential_scope = format!("{}/{}/s3/aws4_request", date_stamp, region);
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{}\n{}",
        amz_date,
        credential_scope,
        sha256_hex(canonical_request.as_bytes())
    );

    let k_date = hmac_sha256(format!("AWS4{}", target.secret).as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let auth_header = format!(
        "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders={}, Signature={}",
        target.username, credential_scope, signed_headers, signature
    );

    let resp = client
        .put(&url)
        .header("Host", host)
        .header("x-amz-date", &amz_date)
        .header("x-amz-content-sha256", &payload_hash)
        .header("Authorization", auth_header)
        .body(body)
        .send()
        .await?;

    if resp.status().is_success() {
        Ok(())
    } else {
        Err(anyhow!("S3 PUT {} 失败: HTTP {}", rel_key, resp.status().as_u16()))
    }
}

pub async fn sync_vault_to_target(vault_root: &Path, target: &RemoteTarget) -> SyncTargetResult {
    let mut uploaded = 0usize;
    let mut skipped = 0usize;

    if !vault_root.exists() {
        return SyncTargetResult {
            target_name: target.name.clone(),
            uploaded_files: 0,
            skipped_files: 0,
            success: false,
            message: "本地 Vault 目录不存在，请先执行一次快照".into(),
        };
    }

    match target.kind.as_str() {
        "local" => {
            let dst_root = Path::new(&target.endpoint);
            if let Err(e) = fs::create_dir_all(dst_root) {
                return SyncTargetResult {
                    target_name: target.name.clone(),
                    uploaded_files: 0,
                    skipped_files: 0,
                    success: false,
                    message: format!("无法创建目标目录: {}", e),
                };
            }
            for entry in WalkDir::new(vault_root).into_iter().filter_map(|e| e.ok()) {
                if !entry.file_type().is_file() {
                    continue;
                }
                if let Ok(rel) = entry.path().strip_prefix(vault_root) {
                    let dst = dst_root.join(rel);
                    if dst.exists() && rel.starts_with("blobs") {
                        skipped += 1;
                        continue;
                    }
                    if let Some(p) = dst.parent() {
                        let _ = fs::create_dir_all(p);
                    }
                    if fs::copy(entry.path(), &dst).is_ok() {
                        uploaded += 1;
                    }
                }
            }
            SyncTargetResult {
                target_name: target.name.clone(),
                uploaded_files: uploaded,
                skipped_files: skipped,
                success: true,
                message: format!("本地/外置盘镜像完成：同步 {} 个，去重跳过 {} 个", uploaded, skipped),
            }
        }
        "webdav" => {
            let client = match Client::builder().timeout(std::time::Duration::from_secs(30)).build() {
                Ok(c) => c,
                Err(e) => {
                    return SyncTargetResult {
                        target_name: target.name.clone(),
                        uploaded_files: 0,
                        skipped_files: 0,
                        success: false,
                        message: e.to_string(),
                    }
                }
            };
            let base = target.endpoint.trim_end_matches('/');
            for entry in WalkDir::new(vault_root).into_iter().filter_map(|e| e.ok()) {
                if !entry.file_type().is_file() {
                    continue;
                }
                if let Ok(rel) = entry.path().strip_prefix(vault_root) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    let url = format!("{}/{}", base, rel_str);
                    if let Ok(bytes) = fs::read(entry.path()) {
                        let mut req = client.put(&url).body(bytes);
                        if !target.username.is_empty() {
                            req = req.basic_auth(&target.username, Some(&target.secret));
                        }
                        match req.send().await {
                            Ok(r) if r.status().is_success() => uploaded += 1,
                            _ => skipped += 1,
                        }
                    }
                }
            }
            SyncTargetResult {
                target_name: target.name.clone(),
                uploaded_files: uploaded,
                skipped_files: skipped,
                success: true,
                message: format!("WebDAV 同步完成：上传 {} 个，跳过/重试 {} 个", uploaded, skipped),
            }
        }
        "s3" => {
            let client = match Client::builder().timeout(std::time::Duration::from_secs(30)).build() {
                Ok(c) => c,
                Err(e) => {
                    return SyncTargetResult {
                        target_name: target.name.clone(),
                        uploaded_files: 0,
                        skipped_files: 0,
                        success: false,
                        message: e.to_string(),
                    }
                }
            };
            for entry in WalkDir::new(vault_root).into_iter().filter_map(|e| e.ok()) {
                if !entry.file_type().is_file() {
                    continue;
                }
                if let Ok(rel) = entry.path().strip_prefix(vault_root) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if let Ok(bytes) = fs::read(entry.path()) {
                        match upload_s3_object(&client, target, &rel_str, bytes).await {
                            Ok(_) => uploaded += 1,
                            Err(_) => skipped += 1,
                        }
                    }
                }
            }
            SyncTargetResult {
                target_name: target.name.clone(),
                uploaded_files: uploaded,
                skipped_files: skipped,
                success: true,
                message: format!("S3/R2 同步完成：上传 {} 个，跳过 {} 个", uploaded, skipped),
            }
        }
        _ => SyncTargetResult {
            target_name: target.name.clone(),
            uploaded_files: 0,
            skipped_files: 0,
            success: false,
            message: format!("不支持的目标类型: {}", target.kind),
        },
    }
}

pub async fn sync_all_enabled_targets(cfg: &AppConfig) -> Vec<SyncTargetResult> {
    let vault_root = Path::new(&cfg.vault_root);
    let mut results = Vec::new();
    for t in &cfg.remote_targets {
        if t.enabled {
            results.push(sync_vault_to_target(vault_root, t).await);
        }
    }
    results
}
