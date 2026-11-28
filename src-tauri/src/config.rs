use crate::crypto::generate_salt_b64;
use crate::models::{
    AppConfig, CustomHotDir, EncryptionConfig, ModelPricing, RemoteTarget, ScheduleConfig,
};
use anyhow::Result;
use std::fs;
use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    let base = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join(".hajimi-vault")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn default_vault_root() -> String {
    config_dir().join("vault").to_string_lossy().to_string()
}

pub fn default_config() -> AppConfig {
    AppConfig {
        vault_root: default_vault_root(),
        redact_secrets: true,
        encryption: EncryptionConfig {
            enabled: false,
            salt_b64: generate_salt_b64(),
            passphrase_hint: String::new(),
        },
        remote_targets: vec![],
        enabled_agents: vec![
            "antigravity".into(),
            "cursor".into(),
            "opencode".into(),
            "claude".into(),
            "codex".into(),
            "vscode".into(),
            "workbuddy".into(),
            "codebuddy".into(),
            "trae".into(),
            "minicode".into(),
            "deepseek_harness".into(),
            "generic_harness".into(),
        ],
        custom_dirs: vec![],
        schedule: ScheduleConfig {
            realtime_enabled: true,
            debounce_seconds: 30,
            scheduled_enabled: true,
            preset: "every30m".into(),
            cron_expr: "*/30 * * * *".into(),
            pause_on_low_battery: true,
            catchup_on_wake: true,
        },
        pricing: vec![
            ModelPricing {
                model_key: "gemini".into(),
                display_name: "gemini-3.1-pro / neon".into(),
                input_per_1m: 1.25,
                output_per_1m: 5.0,
            },
            ModelPricing {
                model_key: "claude".into(),
                display_name: "claude-sonnet-4 / opus-4".into(),
                input_per_1m: 3.0,
                output_per_1m: 15.0,
            },
            ModelPricing {
                model_key: "codex".into(),
                display_name: "gpt-5-codex / o3-mini".into(),
                input_per_1m: 2.5,
                output_per_1m: 10.0,
            },
            ModelPricing {
                model_key: "deepseek".into(),
                display_name: "deepseek-r1 / v3".into(),
                input_per_1m: 0.55,
                output_per_1m: 2.19,
            },
        ],
        monthly_budget_usd: 150.0,
        monthly_sub_usd: 40.0,
    }
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
            for d in &mut cfg.custom_dirs {
                let p = PathBuf::from(&d.path);
                d.exists = p.exists();
            }
            if cfg.encryption.salt_b64.is_empty() {
                cfg.encryption.salt_b64 = generate_salt_b64();
            }
            return cfg;
        }
    }
    let cfg = default_config();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let raw = serde_json::to_string_pretty(cfg)?;
    fs::write(config_path(), raw)?;
    Ok(())
}

pub fn add_custom_dir(path: String, mode: String) -> Result<AppConfig> {
    let mut cfg = load_config();
    let p = PathBuf::from(&path);
    let exists = p.exists();
    let size_bytes = if exists {
        crate::discovery::dir_size_fast(&p, 2000)
    } else {
        0
    };
    cfg.custom_dirs.push(CustomHotDir {
        id: uuid::Uuid::new_v4().to_string(),
        path,
        mode,
        enabled: true,
        exists,
        size_bytes,
    });
    save_config(&cfg)?;
    Ok(cfg)
}

pub fn remove_custom_dir(id: &str) -> Result<AppConfig> {
    let mut cfg = load_config();
    cfg.custom_dirs.retain(|d| d.id != id);
    save_config(&cfg)?;
    Ok(cfg)
}

pub fn add_remote_target(target: RemoteTarget) -> Result<AppConfig> {
    let mut cfg = load_config();
    cfg.remote_targets.push(target);
    save_config(&cfg)?;
    Ok(cfg)
}

pub fn remove_remote_target(id: &str) -> Result<AppConfig> {
    let mut cfg = load_config();
    cfg.remote_targets.retain(|t| t.id != id);
    save_config(&cfg)?;
    Ok(cfg)
}
