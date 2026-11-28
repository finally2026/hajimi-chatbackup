import { invoke } from "@tauri-apps/api/core";
import type {
  AgentSource,
  AppConfig,
  DaemonStatus,
  IntegrityReport,
  RemoteTarget,
  SessionDetail,
  SessionSummary,
  SnapshotRecord,
  SyncTargetResult,
  UsageAnalytics,
} from "./types";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function apiGetConfig(): Promise<AppConfig> {
  return invoke<AppConfig>("get_config");
}

export async function apiSaveConfig(cfg: AppConfig): Promise<AppConfig> {
  return invoke<AppConfig>("save_app_config", { cfg });
}

export async function apiAddCustomDir(path: string, mode: string): Promise<AppConfig> {
  return invoke<AppConfig>("add_custom_hot_dir", { path, mode });
}

export async function apiRemoveCustomDir(id: string): Promise<AppConfig> {
  return invoke<AppConfig>("remove_custom_hot_dir", { id });
}

export async function apiAddRemoteTarget(target: RemoteTarget): Promise<AppConfig> {
  return invoke<AppConfig>("add_remote_target", { target });
}

export async function apiRemoveRemoteTarget(id: string): Promise<AppConfig> {
  return invoke<AppConfig>("remove_remote_target", { id });
}

export async function apiTestRemoteTarget(target: RemoteTarget): Promise<string> {
  return invoke<string>("test_remote_target", { target });
}

export async function apiSyncRemoteTargets(): Promise<SyncTargetResult[]> {
  return invoke<SyncTargetResult[]>("sync_remote_targets");
}

export async function apiGenerateRecoveryKey(): Promise<string> {
  return invoke<string>("generate_recovery_key");
}

export async function apiGetDaemonStatus(): Promise<DaemonStatus> {
  return invoke<DaemonStatus>("get_daemon_status");
}

export async function apiToggleRealtimeSync(enabled: boolean): Promise<DaemonStatus> {
  return invoke<DaemonStatus>("toggle_realtime_sync", { enabled });
}

export async function apiDiscoverAgents(): Promise<AgentSource[]> {
  return invoke<AgentSource[]>("discover_all_agents");
}

export async function apiListSessions(limit = 200): Promise<SessionSummary[]> {
  return invoke<SessionSummary[]>("list_sessions", { limit });
}

export async function apiGetSessionDetail(summary: SessionSummary): Promise<SessionDetail> {
  return invoke<SessionDetail>("get_session_detail", { summary });
}

export async function apiExportSessionMd(summary: SessionSummary, outputDir?: string): Promise<string> {
  return invoke<string>("export_session_md", { summary, outputDir: outputDir ?? null });
}

export async function apiRunBackupNow(passphrase?: string): Promise<SnapshotRecord> {
  return invoke<SnapshotRecord>("run_backup_now", { passphrase: passphrase || null });
}

export async function apiSetVaultRootAndBackup(
  vaultRoot: string,
  passphrase?: string
): Promise<[AppConfig, SnapshotRecord]> {
  return invoke<[AppConfig, SnapshotRecord]>("set_vault_root_and_backup", {
    vaultRoot,
    passphrase: passphrase || null,
  });
}

export async function apiGetSnapshots(): Promise<SnapshotRecord[]> {
  return invoke<SnapshotRecord[]>("get_snapshots");
}

export async function apiVerifyVault(passphrase?: string): Promise<IntegrityReport> {
  return invoke<IntegrityReport>("verify_vault", { passphrase: passphrase || null });
}

export async function apiRestoreSnapshot(params: {
  snapshotId: string;
  targetDir: string;
  mode: "extract" | "native";
  passphrase?: string;
  oldPrefix?: string;
  newPrefix?: string;
}): Promise<number> {
  return invoke<number>("restore_snapshot_to", {
    snapshotId: params.snapshotId,
    targetDir: params.targetDir,
    mode: params.mode,
    passphrase: params.passphrase || null,
    oldPrefix: params.oldPrefix || null,
    newPrefix: params.newPrefix || null,
  });
}

export async function apiGetUsageAnalytics(): Promise<UsageAnalytics> {
  return invoke<UsageAnalytics>("get_usage_analytics");
}

export async function apiExportUsageCsv(): Promise<string> {
  return invoke<string>("export_usage_csv_report");
}

export function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return (bytes / 1024 ** 3).toFixed(2) + " GB";
  if (bytes >= 1024 ** 2) return (bytes / 1024 ** 2).toFixed(1) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(1) + " KB";
  return bytes + " B";
}
