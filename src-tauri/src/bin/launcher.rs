#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    // Candidate locations for the main Hajimi Vault executable
    let candidates = [
        exe_dir.join("HajimiVault.exe"),
        exe_dir.join("hajimi-chatbackup.exe"),
        exe_dir.join("release").join("HajimiVault.exe"),
        exe_dir
            .join("src-tauri")
            .join("target")
            .join("release")
            .join("hajimi-chatbackup.exe"),
        exe_dir
            .join("src-tauri")
            .join("target")
            .join("debug")
            .join("hajimi-chatbackup.exe"),
    ];

    for app_path in &candidates {
        if app_path.exists() {
            let _ = Command::new(app_path).current_dir(&exe_dir).spawn();
            return;
        }
    }

    // Fallback: launch via npm tauri dev if compiled binary is missing
    let _ = Command::new("cmd")
        .args(["/C", "npm.cmd", "run", "tauri", "dev"])
        .current_dir(&exe_dir)
        .spawn();
}
