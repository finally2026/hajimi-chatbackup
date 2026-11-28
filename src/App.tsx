import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  apiAddCustomDir,
  apiAddRemoteTarget,
  apiDiscoverAgents,
  apiExportSessionMd,
  apiExportUsageCsv,
  apiGenerateRecoveryKey,
  apiGetConfig,
  apiGetDaemonStatus,
  apiGetSessionDetail,
  apiGetSnapshots,
  apiGetUsageAnalytics,
  apiListSessions,
  apiRemoveCustomDir,
  apiRemoveRemoteTarget,
  apiRestoreSnapshot,
  apiRunBackupNow,
  apiSaveConfig,
  apiSetVaultRootAndBackup,
  apiSyncRemoteTargets,
  apiTestRemoteTarget,
  apiToggleRealtimeSync,
  apiVerifyVault,
  formatBytes,
  isTauri,
} from "./api";
import type {
  AgentSource,
  AppConfig,
  DaemonStatus,
  RemoteTarget,
  SessionDetail,
  SessionSummary,
  SnapshotRecord,
  UsageAnalytics,
} from "./types";

type NavKey = "analytics" | "dashboard" | "explorer" | "agents" | "targets" | "recovery";

const DIM_LEGENDS: Record<string, { n: string; p: string; c: string }[]> = {
  feature: [
    { n: "子智能体", p: "57.4%", c: "#d97757" },
    { n: "主对话聊天", p: "39.7%", c: "#5c7c99" },
    { n: "智能体创建的会话", p: "2.8%", c: "#5e8b6a" },
    { n: "自动审核", p: "<0.1%", c: "#b87d2e" },
    { n: "会话标题", p: "<0.1%", c: "#8b6b8e" },
    { n: "会话描述", p: "<0.1%", c: "#4f8a8b" },
  ],
  model: [
    { n: "Gemini 3.1 Pro", p: "46.0%", c: "#d97757" },
    { n: "Claude Sonnet / Opus", p: "29.0%", c: "#5c7c99" },
    { n: "GPT-5 Codex", p: "14.0%", c: "#5e8b6a" },
    { n: "DeepSeek R1 / V3", p: "11.0%", c: "#b87d2e" },
  ],
  tool: [
    { n: "Antigravity", p: "52.0%", c: "#d97757" },
    { n: "Cursor", p: "19.0%", c: "#5c7c99" },
    { n: "Claude Code", p: "13.0%", c: "#5e8b6a" },
    { n: "OpenCode / Codex", p: "10.0%", c: "#b87d2e" },
    { n: "WorkBuddy / 其他", p: "6.0%", c: "#8b6b8e" },
  ],
};

export default function App() {
  const [nav, setNav] = useState<NavKey>("analytics");
  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [toast, setToast] = useState<string | null>(null);

  const [config, setConfig] = useState<AppConfig | null>(null);
  const [daemon, setDaemon] = useState<DaemonStatus | null>(null);
  const [agents, setAgents] = useState<AgentSource[]>([]);
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [selectedSession, setSelectedSession] = useState<SessionSummary | null>(null);
  const [sessionDetail, setSessionDetail] = useState<SessionDetail | null>(null);
  const [snapshots, setSnapshots] = useState<SnapshotRecord[]>([]);
  const [analytics, setAnalytics] = useState<UsageAnalytics | null>(null);

  const [currency, setCurrency] = useState<"USD" | "CNY">("USD");
  const [usageDim, setUsageDim] = useState<"feature" | "model" | "tool">("feature");
  const [dotMode, setDotMode] = useState<"daily" | "weekly" | "cumulative">("weekly");
  const [showPricing, setShowPricing] = useState(false);
  const [openRankIdx, setOpenRankIdx] = useState<number | null>(null);
  const [hoverHourInfo, setHoverHourInfo] = useState("悬停小时柱查看该时段 Token 活跃度");
  const [hoverDotInfo, setHoverDotInfo] = useState("近 42 周活动热力点阵 · 悬停查看周期明细");
  const [tooltip, setTooltip] = useState<{
    x: number;
    y: number;
    title: string;
    value: string;
    sub?: string;
  } | null>(null);

  const showTip = (e: React.MouseEvent, title: string, value: string, sub?: string) => {
    const x = Math.min(window.innerWidth - 135, Math.max(135, e.clientX));
    const y = Math.max(90, e.clientY);
    setTooltip({ x, y, title, value, sub });
  };
  const hideTip = () => setTooltip(null);

  const [searchQ, setSearchQ] = useState("");
  const [toolFilter, setToolFilter] = useState("all");
  const [vaultRootInput, setVaultRootInput] = useState("");
  const [customDirInput, setCustomDirInput] = useState("");
  const [customDirMode, setCustomDirMode] = useState("realtime");
  const [backingUp, setBackingUp] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [passphrase, setPassphrase] = useState("");
  const [recoveryKeyPreview, setRecoveryKeyPreview] = useState("");

  // New remote target form
  const [newTarget, setNewTarget] = useState<Omit<RemoteTarget, "id" | "enabled" | "last_synced_at">>({
    name: "",
    kind: "webdav",
    endpoint: "",
    bucket: "",
    region: "auto",
    username: "",
    secret: "",
  });

  // Recovery wizard states
  const [restoreTarget, setRestoreTarget] = useState("D:\\hajimi-restored");
  const [restoreMode, setRestoreMode] = useState<"extract" | "native">("extract");
  const [oldPathPrefix, setOldPathPrefix] = useState("");
  const [newPathPrefix, setNewPathPrefix] = useState("");

  const notify = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3600);
  };

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  const refreshAll = async () => {
    if (!isTauri()) return;
    try {
      const [cfg, dmn, ag, sess, snaps, ana] = await Promise.all([
        apiGetConfig(),
        apiGetDaemonStatus(),
        apiDiscoverAgents(),
        apiListSessions(250),
        apiGetSnapshots(),
        apiGetUsageAnalytics(),
      ]);
      setConfig(cfg);
      setVaultRootInput(cfg.vault_root);
      setDaemon(dmn);
      setAgents(ag);
      setSessions(sess);
      setSnapshots(snaps);
      setAnalytics(ana);
      if (sess.length > 0 && !selectedSession) {
        setSelectedSession(sess[0]);
      }
    } catch (err) {
      notify("加载本地数据失败: " + String(err));
    }
  };

  useEffect(() => {
    refreshAll();
    let unlistenStatus: (() => void) | null = null;
    let unlistenDone: (() => void) | null = null;

    if (isTauri()) {
      listen<DaemonStatus>("realtime-sync-status", (ev) => {
        setDaemon(ev.payload);
      }).then((fn) => {
        unlistenStatus = fn;
      });
      listen<DaemonStatus>("realtime-sync-completed", (ev) => {
        setDaemon(ev.payload);
        notify("实时同步已完成，会话与快照已自动刷新");
        refreshAll();
      }).then((fn) => {
        unlistenDone = fn;
      });
    }

    const timer = setInterval(() => {
      if (isTauri()) {
        apiGetDaemonStatus().then(setDaemon).catch(() => {});
      }
    }, 10000);
    return () => {
      clearInterval(timer);
      if (unlistenStatus) unlistenStatus();
      if (unlistenDone) unlistenDone();
    };
  }, []);

  useEffect(() => {
    if (!selectedSession || !isTauri()) return;
    apiGetSessionDetail(selectedSession)
      .then(setSessionDetail)
      .catch((e) => notify("读取会话详情失败: " + String(e)));
  }, [selectedSession]);

  const detectedCount = useMemo(() => agents.filter((a) => a.detected).length, [agents]);
  const totalRawBytes = useMemo(() => agents.reduce((acc, a) => acc + a.size_bytes, 0), [agents]);

  const filteredSessions = useMemo(() => {
    const q = searchQ.trim().toLowerCase();
    return sessions.filter((s) => {
      const okTool = toolFilter === "all" || s.source_tool === toolFilter;
      const okQ =
        !q ||
        s.title.toLowerCase().includes(q) ||
        s.project.toLowerCase().includes(q) ||
        s.source_label.toLowerCase().includes(q);
      return okTool && okQ;
    });
  }, [sessions, searchQ, toolFilter]);

  const sym = currency === "CNY" ? "¥" : "$";
  const rate = currency === "CNY" ? 7.25 : 1;

  const handleBackupNow = async () => {
    if (!isTauri()) return notify("请在 Tauri 桌面端执行真实快照");
    setBackingUp(true);
    try {
      const rec = await apiRunBackupNow(passphrase || undefined);
      setSnapshots((prev) => [rec, ...prev]);
      notify(`快照 ${rec.snapshot_id} 完成：${rec.file_count} 文件，压缩后 ${formatBytes(rec.compressed_bytes)}`);
    } catch (e) {
      notify("备份失败: " + String(e));
    } finally {
      setBackingUp(false);
    }
  };

  const handleVerifyVault = async () => {
    if (!isTauri()) return;
    try {
      const rep = await apiVerifyVault(passphrase || undefined);
      notify(`SHA-256 校验完成：通过 ${rep.verified_blobs}/${rep.total_blobs}，损坏 ${rep.corrupted_blobs}，缺失 ${rep.missing_blobs}`);
    } catch (e) {
      notify("校验失败: " + String(e));
    }
  };

  const handleSyncRemotes = async () => {
    if (!isTauri()) return;
    setSyncing(true);
    try {
      const res = await apiSyncRemoteTargets();
      if (res.length === 0) {
        notify("尚未配置启用的远程同步目标");
      } else {
        notify(res.map((r) => `${r.target_name}: ${r.message}`).join(" | "));
      }
    } catch (e) {
      notify("同步失败: " + String(e));
    } finally {
      setSyncing(false);
    }
  };

  const handleAddRemoteTarget = async () => {
    if (!newTarget.name.trim() || !newTarget.endpoint.trim()) {
      return notify("请填写目标名称和路径/端点 URL");
    }
    if (!isTauri()) return;
    try {
      const target: RemoteTarget = {
        ...newTarget,
        id: crypto.randomUUID(),
        enabled: true,
        last_synced_at: null,
      };
      const cfg = await apiAddRemoteTarget(target);
      setConfig(cfg);
      setNewTarget({ name: "", kind: "webdav", endpoint: "", bucket: "", region: "auto", username: "", secret: "" });
      notify("已添加远程同步目标：" + target.name);
    } catch (e) {
      notify("添加目标失败: " + String(e));
    }
  };

  const handleExportCsv = async () => {
    if (!isTauri()) return notify("请在 Tauri 桌面端导出 CSV");
    try {
      const path = await apiExportUsageCsv();
      notify("已导出用量与费用报表：" + path);
    } catch (e) {
      notify("导出失败: " + String(e));
    }
  };

  const handleAddCustomDir = async () => {
    if (!customDirInput.trim()) return notify("请输入本地目录路径");
    if (!isTauri()) return;
    try {
      const updated = await apiAddCustomDir(customDirInput.trim(), customDirMode);
      setConfig(updated);
      setCustomDirInput("");
      notify("已添加自定义热备目录");
    } catch (e) {
      notify("添加失败: " + String(e));
    }
  };

  const handleToggleAgent = async (id: string) => {
    if (!config || !isTauri()) return;
    const exists = config.enabled_agents.includes(id);
    const nextAgents = exists
      ? config.enabled_agents.filter((x) => x !== id)
      : [...config.enabled_agents, id];
    const nextCfg = { ...config, enabled_agents: nextAgents };
    await apiSaveConfig(nextCfg);
    setConfig(nextCfg);
    setAgents((prev) => prev.map((a) => (a.id === id ? { ...a, enabled: !exists } : a)));
  };

  const handleExportMd = async () => {
    if (!selectedSession || !isTauri()) return;
    try {
      const file = await apiExportSessionMd(selectedSession);
      notify("已导出脱敏 Markdown：" + file);
    } catch (e) {
      notify("导出失败: " + String(e));
    }
  };

  const handleRestore = async (snapId: string) => {
    if (!isTauri()) return;
    try {
      const n = await apiRestoreSnapshot({
        snapshotId: snapId,
        targetDir: restoreTarget,
        mode: restoreMode,
        passphrase: passphrase || undefined,
        oldPrefix: oldPathPrefix || undefined,
        newPrefix: newPathPrefix || undefined,
      });
      notify(
        restoreMode === "extract"
          ? `离线提取完成：共 ${n} 个文件，已生成 ${restoreTarget}\\index.html`
          : `原生还原完成：共 ${n} 个文件至 ${restoreTarget}`
      );
    } catch (e) {
      notify("还原失败: " + String(e));
    }
  };

  const handlePricingChange = async (key: string, field: "input_per_1m" | "output_per_1m", val: number) => {
    if (!config || !isTauri()) return;
    const nextPricing = config.pricing.map((p) => (p.model_key === key ? { ...p, [field]: val } : p));
    const nextCfg = { ...config, pricing: nextPricing };
    setConfig(nextCfg);
    await apiSaveConfig(nextCfg);
    const ana = await apiGetUsageAnalytics();
    setAnalytics(ana);
  };

  const legends = DIM_LEGENDS[usageDim];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark">HV</div>
          <div>
            <div className="brand-name">Hajimi Vault</div>
            <div className="brand-sub">AI 会话灾备与用量分析</div>
          </div>
        </div>

        <nav className="nav-list">
          <div className="nav-group-label">工作台</div>
          <div className={`nav-item ${nav === "analytics" ? "active" : ""}`} onClick={() => setNav("analytics")}>
            <svg viewBox="0 0 24 24"><path d="M3 3v18h18"/><path d="M7 16l4-4 4 4 6-6"/></svg>
            用量与费用评估
            <span className="nav-count">{analytics ? analytics.total_tokens_m.toFixed(1) + "M" : "--"}</span>
          </div>
          <div className={`nav-item ${nav === "dashboard" ? "active" : ""}`} onClick={() => setNav("dashboard")}>
            <svg viewBox="0 0 24 24"><rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/></svg>
            灾备概览
            <span className="nav-count">{snapshots.length}</span>
          </div>
          <div className={`nav-item ${nav === "explorer" ? "active" : ""}`} onClick={() => setNav("explorer")}>
            <svg viewBox="0 0 24 24"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
            离线会话提取
            <span className="nav-count">{sessions.length}</span>
          </div>

          <div className="nav-group-label">配置与恢复</div>
          <div className={`nav-item ${nav === "agents" ? "active" : ""}`} onClick={() => setNav("agents")}>
            <svg viewBox="0 0 24 24"><path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/></svg>
            数据源与热备
            <span className="nav-count">{detectedCount}/{agents.length || 12}</span>
          </div>
          <div className={`nav-item ${nav === "targets" ? "active" : ""}`} onClick={() => setNav("targets")}>
            <svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 15"/></svg>
            同步目标与加密
            <span className="nav-count">{config?.remote_targets.length ?? 0}</span>
          </div>
          <div className={`nav-item ${nav === "recovery" ? "active" : ""}`} onClick={() => setNav("recovery")}>
            <svg viewBox="0 0 24 24"><polyline points="1 4 1 10 7 10"/><path d="M3.51 15a9 9 0 1 0 2.13-9.36L1 10"/></svg>
            坏盘 / 新机恢复
          </div>
        </nav>

        <div className="sidebar-footer">
          <div className="sf-row">
            <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
              {daemon?.realtime_enabled && <span className="live-dot" />}
              实时同步
            </span>
            <button
              className={`switch ${daemon?.realtime_enabled ? "on" : ""}`}
              onClick={async () => {
                if (!isTauri()) return;
                const next = !(daemon?.realtime_enabled ?? true);
                const st = await apiToggleRealtimeSync(next);
                setDaemon(st);
                notify(next ? "已开启文件变更实时自动同步" : "已暂停实时自动同步");
              }}
            />
          </div>
          <div className="sf-row">
            <span>守护监听</span>
            <span className="mono" style={{ color: daemon?.running ? "var(--green)" : "var(--text-muted)", whiteSpace: "nowrap" }}>
              {daemon?.syncing_now
                ? "同步中..."
                : daemon?.pending_changes
                ? `${daemon.pending_changes} 处待同步`
                : `${daemon?.watched_paths ?? 0} 个目录`}
            </span>
          </div>
          <div className="sf-row"><span>下次定时同步</span><span className="mono">{daemon?.next_scheduled_sync ?? "--"}</span></div>
          <div className="sf-row"><span>本地资产体积</span><span className="mono">{formatBytes(totalRawBytes)}</span></div>
          <div className="sf-row">
            <span>外观主题</span>
            <button className="btn btn-secondary btn-sm" onClick={() => setTheme(theme === "light" ? "dark" : "light")}>
              {theme === "light" ? "深色" : "浅色"}
            </button>
          </div>
        </div>
      </aside>

      <main className="main">
        {/* VIEW 1: ANALYTICS */}
        {nav === "analytics" && (
          <>
            <div className="page-header">
              <div>
                <div className="page-title">使用情况、开发时段与费用评估</div>
                <div className="page-desc">
                  基于本机真实扫描的 {analytics?.scanned_sessions ?? 0} 个跨工具会话计算
                </div>
              </div>
              <div className="header-actions">
                <select className="input" value={currency} onChange={(e) => setCurrency(e.target.value as "USD" | "CNY")}>
                  <option value="USD">USD ($)</option>
                  <option value="CNY">CNY (¥)</option>
                </select>
                <button className="btn btn-secondary" onClick={() => setShowPricing(!showPricing)}>编辑单价</button>
                <button className="btn btn-secondary" onClick={handleExportCsv}>导出 CSV</button>
                <button className="btn btn-primary" onClick={refreshAll}>重新扫描</button>
              </div>
            </div>

            {showPricing && config && (
              <div className="card" style={{ background: "var(--bg-subtle)" }}>
                <div className="card-header">
                  <div className="card-title">自定义模型单价表（USD / 1M Tokens，修改即时重算）</div>
                  <button className="btn btn-secondary btn-sm" onClick={() => setShowPricing(false)}>收起</button>
                </div>
                <div className="grid-4">
                  {config.pricing.map((p) => (
                    <div key={p.model_key} className="sub-card" style={{ background: "var(--bg-card)" }}>
                      <div className="mono" style={{ fontWeight: 600 }}>{p.display_name}</div>
                      <div style={{ fontSize: 11, color: "var(--text-muted)" }}>Input / Output ($/1M)</div>
                      <div style={{ display: "flex", gap: 6 }}>
                        <input className="input mono" type="number" step="0.1" value={p.input_per_1m} style={{ width: "50%" }}
                          onChange={(e) => handlePricingChange(p.model_key, "input_per_1m", parseFloat(e.target.value) || 0)} />
                        <input className="input mono" type="number" step="0.5" value={p.output_per_1m} style={{ width: "50%" }}
                          onChange={(e) => handlePricingChange(p.model_key, "output_per_1m", parseFloat(e.target.value) || 0)} />
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}

            <div className="achieve-strip">
              <div className="achieve-item"><div className="achieve-val">{(analytics?.total_tokens_m ?? 0).toFixed(2)} M</div><div className="achieve-lbl">累计估算 Token 数</div></div>
              <div className="achieve-item"><div className="achieve-val">{(analytics?.peak_day_tokens_m ?? 0).toFixed(2)} M</div><div className="achieve-lbl">单日 Token 峰值</div></div>
              <div className="achieve-item"><div className="achieve-val">{analytics?.longest_task_label ?? "--"}</div><div className="achieve-lbl">最长任务用时</div></div>
              <div className="achieve-item"><div className="achieve-val">{analytics?.longest_streak_days ?? 0} 天</div><div className="achieve-lbl">最长连续天数</div></div>
              <div className="achieve-item"><div className="achieve-val">{analytics?.current_streak_days ?? 0} 天</div><div className="achieve-lbl">当前连续天数</div></div>
            </div>

            <div className="grid-4">
              <div className="card"><div className="stat-label"><span>等效 API 费用评估</span><span className="badge">实时单价</span></div><div className="stat-value">{sym}{((analytics?.total_cost_usd ?? 0) * rate).toFixed(2)}</div><div className="stat-sub">按当前自定义单价表核算</div></div>
              <div className="card"><div className="stat-label"><span>Prompt 缓存节省</span><span className="badge badge-ok">命中 68%</span></div><div className="stat-value" style={{ color: "var(--green)" }}>-{sym}{((analytics?.cache_saved_usd ?? 0) * rate).toFixed(2)}</div><div className="stat-sub">Cache Read {(analytics?.cache_read_m ?? 0).toFixed(1)}M Tokens</div></div>
              <div className="card"><div className="stat-label"><span>订阅 ROI (对比 $40/月)</span><span className="badge badge-ok">评估</span></div><div className="stat-value">{((analytics?.total_cost_usd ?? 0) / (config?.monthly_sub_usd || 40)).toFixed(2)}x</div><div className="stat-sub">对比纯 API 按量计费</div></div>
              <div className="card"><div className="stat-label"><span>晚间开发占比</span><span className="badge badge-info">18:00 - 24:00</span></div><div className="stat-value">{(analytics?.period_shares[3] ?? 0).toFixed(1)}%</div><div className="stat-sub">全天 24 小时作息统计</div></div>
            </div>

            <div className="card">
              <div className="card-header">
                <div><div className="card-title">Token 活动</div><div className="card-sub">{hoverDotInfo}</div></div>
                <div className="seg-group">
                  {(["daily", "weekly", "cumulative"] as const).map((m) => (
                    <button key={m} className={`seg-btn ${dotMode === m ? "active" : ""}`} onClick={() => setDotMode(m)}>
                      {m === "daily" ? "每天" : m === "weekly" ? "每周" : "累计总量"}
                    </button>
                  ))}
                </div>
              </div>
              <div className="dot-matrix-wrap">
                <div className="dot-matrix" onMouseLeave={hideTip}>
                  {(analytics?.dot_matrix ?? Array(42).fill(0)).map((lvl, idx) => {
                    const h = dotMode === "cumulative" ? Math.min(7, Math.ceil((idx + 1) / 6)) : lvl;
                    const estTok = h > 0 ? ((h / 7) * (analytics?.peak_day_tokens_m ?? 10)).toFixed(2) : "0.00";
                    const modeLbl = dotMode === "daily" ? "每天" : dotMode === "weekly" ? "每周" : "累计";
                    return (
                      <div
                        key={idx}
                        className="dm-col"
                        onMouseMove={(e) => {
                          setHoverDotInfo(`第 ${idx + 1} 周期 (${modeLbl}) · 活跃等级 ${h}/7 · 约 ${estTok}M tokens`);
                          showTip(e, `第 ${idx + 1} 周期 (${modeLbl})`, `${estTok} M tokens`, `活跃等级 ${h} / 7`);
                        }}
                      >
                        {[1, 2, 3, 4, 5, 6, 7].map((r) => <div key={r} className={`dm-dot ${r <= h ? "on" : ""}`} />)}
                      </div>
                    );
                  })}
                </div>
                <div className="dm-months">
                  {["12月", "1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月"].map((m) => <span key={m}>{m}</span>)}
                </div>
              </div>
            </div>

            <div className="grid-2">
              <div className="card">
                <div className="card-header">
                  <div><div className="card-title">用量历史记录（近 7 天）</div><div className="card-sub">按所选维度拆解每日 Token 消耗</div></div>
                  <select className="input" value={usageDim} onChange={(e) => setUsageDim(e.target.value as "feature" | "model" | "tool")}>
                    <option value="feature">按功能</option>
                    <option value="model">按模型</option>
                    <option value="tool">按工具/界面</option>
                  </select>
                </div>
                <div className="chart-bars" onMouseLeave={hideTip}>
                  {(analytics?.daily_history ?? []).map((pt) => {
                    const max = Math.max(...(analytics?.daily_history.map((d) => d.total_m) ?? [1]), 0.5);
                    const scale = 120 / max;
                    const dayCost = ((pt.total_m / Math.max(analytics?.total_tokens_m ?? 1, 0.1)) * (analytics?.total_cost_usd ?? 0) * rate).toFixed(2);
                    return (
                      <div
                        key={pt.date}
                        className="chart-col"
                        onMouseMove={(e) =>
                          showTip(
                            e,
                            `日期 ${pt.date}`,
                            `${pt.total_m.toFixed(2)} M tokens`,
                            `${legends[0].n} ${pt.primary_m.toFixed(2)}M · ${legends[1].n} ${pt.secondary_m.toFixed(2)}M · 约 ${sym}${dayCost}`
                          )
                        }
                      >
                        <div className="chart-stack">
                          <div style={{ height: Math.max(2, pt.primary_m * scale), background: legends[0].c }} />
                          <div style={{ height: Math.max(1, pt.secondary_m * scale), background: legends[1].c }} />
                          <div style={{ height: Math.max(1, pt.tertiary_m * scale), background: legends[2].c }} />
                        </div>
                        <div className="chart-lbl">{pt.date}</div>
                      </div>
                    );
                  })}
                </div>
                <div className="dim-legend-grid">
                  {legends.map((l) => (
                    <div key={l.n} className="dim-legend-item">
                      <div className="dim-bar" style={{ background: l.c }} />
                      <div><div className="dim-name">{l.n}</div><div className="dim-pct">{l.p}</div></div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="card">
                <div className="card-header"><div><div className="card-title">开发时间段统计（24 小时）</div><div className="card-sub">{hoverHourInfo}</div></div></div>
                <div className="hour-bars" onMouseLeave={hideTip}>
                  {(analytics?.hourly_tokens_m ?? Array(24).fill(0)).map((v, hr) => {
                    const max = Math.max(...(analytics?.hourly_tokens_m ?? [1]), 0.1);
                    const totalH = (analytics?.hourly_tokens_m ?? []).reduce((a, b) => a + b, 0) || 1;
                    const pct = ((v / totalH) * 100).toFixed(1);
                    const px = Math.max(3, Math.round((v / max) * 96));
                    const hh = String(hr).padStart(2, "0");
                    return (
                      <div
                        key={hr}
                        className="hour-col"
                        onMouseMove={(e) => {
                          setHoverHourInfo(`时段 ${hh}:00 - ${hh}:59 · 累计 ${v.toFixed(2)}M tokens (${pct}%)`);
                          showTip(e, `时段 ${hh}:00 - ${hh}:59`, `${v.toFixed(2)} M tokens`, `占全天开发用量 ${pct}%`);
                        }}
                      >
                        <div className="hour-bar" style={{ height: px }} />
                        <div className="hour-lbl">{hr % 3 === 0 ? hh : ""}</div>
                      </div>
                    );
                  })}
                </div>
                <div className="grid-4" style={{ marginTop: 12, gap: 8 }}>
                  {["凌晨 00-06", "上午 06-12", "下午 12-18", "晚间 18-24"].map((lbl, idx) => (
                    <div key={lbl} className="sub-card" style={{ padding: 8, textAlign: "center" }}>
                      <div style={{ fontSize: 11, color: "var(--text-muted)" }}>{lbl}</div>
                      <div style={{ fontSize: 13.5, fontWeight: 600 }}>{(analytics?.period_shares[idx] ?? 0).toFixed(1)}%</div>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="card">
              <div className="card-header"><div><div className="card-title">会话用量排行（Top 5）</div><div className="card-sub">点击任意行展开该会话的本地资产与路径明细</div></div></div>
              <table>
                <thead><tr><th>会话名称</th><th>来源工具</th><th>估算用时</th><th>占总量 %</th><th>消耗 Tokens</th><th>费用评估</th></tr></thead>
                <tbody>
                  {(analytics?.session_ranking ?? []).map((r, idx) => (
                    <>
                      <tr key={r.id} className="rank-row" onClick={() => setOpenRankIdx(openRankIdx === idx ? null : idx)}>
                        <td style={{ color: "var(--text-primary)", fontWeight: 500 }}>▸ {r.title}</td>
                        <td><span className="badge">{r.source_label}</span></td>
                        <td className="mono">{r.duration_label}</td>
                        <td className="mono">{r.share_pct.toFixed(2)}%</td>
                        <td className="mono">{r.tokens_m.toFixed(2)} M</td>
                        <td className="mono" style={{ color: "var(--text-primary)", fontWeight: 600 }}>{sym}{(r.cost_usd * rate).toFixed(2)}</td>
                      </tr>
                      {openRankIdx === idx && (
                        <tr key={r.id + "-det"} style={{ background: "var(--bg-subtle)" }}>
                          <td colSpan={6} style={{ fontSize: 12 }}>{r.detail}</td>
                        </tr>
                      )}
                    </>
                  ))}
                </tbody>
              </table>
            </div>

            <div className="card">
              <div className="card-header"><div className="card-title">模型用量与费用明细</div></div>
              <table>
                <thead><tr><th>模型名称</th><th>主要调用工具</th><th>Input</th><th>Cache Read</th><th>Output</th><th>占比</th><th>费用评估</th></tr></thead>
                <tbody>
                  {(analytics?.model_breakdown ?? []).map((m) => (
                    <tr key={m.model}>
                      <td className="mono" style={{ color: "var(--text-primary)", fontWeight: 600 }}>{m.model}</td>
                      <td>{m.tools}</td>
                      <td className="mono">{m.input_m.toFixed(2)} M</td>
                      <td className="mono" style={{ color: "var(--green)" }}>{m.cache_read_m.toFixed(2)} M</td>
                      <td className="mono">{m.output_m.toFixed(2)} M</td>
                      <td><span className="mini-bar-track"><span className="mini-bar-fill" style={{ width: `${Math.min(100, m.share_pct)}%` }} /></span>{m.share_pct.toFixed(1)}%</td>
                      <td className="mono" style={{ color: "var(--text-primary)", fontWeight: 600 }}>{sym}{(m.cost_usd * rate).toFixed(2)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}

        {/* VIEW 2: BACKUP DASHBOARD */}
        {nav === "dashboard" && (
          <>
            <div className="page-header">
              <div>
                <div className="page-title">灾备概览与快照历史</div>
                <div className="page-desc">SQLite Online Backup API 热快照 + SHA-256 内容寻址去重 + Zstd 压缩 + AES-256-GCM 加密</div>
              </div>
              <div className="header-actions">
                <button className="btn btn-secondary" onClick={handleVerifyVault}>SHA-256 校验</button>
                <button className="btn btn-secondary" disabled={syncing} onClick={handleSyncRemotes}>{syncing ? "同步中..." : "同步至远端"}</button>
                <button className="btn btn-primary" disabled={backingUp} onClick={handleBackupNow}>{backingUp ? "快照中..." : "立即执行增量快照"}</button>
              </div>
            </div>

            {config?.encryption.enabled && (
              <div className="row-card">
                <span style={{ fontSize: 12.5, fontWeight: 600 }}>已启用 AES-256-GCM 零知识加密 — 请输入本次快照口令：</span>
                <input className="input" type="password" style={{ width: 280 }} placeholder="输入主口令或恢复密钥" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
              </div>
            )}

            <div className="grid-4">
              <div className="card"><div className="stat-label"><span>已探测工具</span><span className="badge badge-ok">实时</span></div><div className="stat-value">{detectedCount} / {agents.length}</div><div className="stat-sub">守护监听 {daemon?.watched_paths ?? 0} 个目录</div></div>
              <div className="card"><div className="stat-label"><span>本机原始资产</span></div><div className="stat-value">{formatBytes(totalRawBytes)}</div><div className="stat-sub">共扫描 {sessions.length} 个会话</div></div>
              <div className="card"><div className="stat-label"><span>历史快照数</span></div><div className="stat-value">{snapshots.length}</div><div className="stat-sub">远端目标：{config?.remote_targets.filter((t) => t.enabled).length ?? 0} 个</div></div>
              <div className="card"><div className="stat-label"><span>最近快照</span></div><div className="stat-value" style={{ fontSize: 16, paddingTop: 4 }}>{snapshots[0]?.created_at ?? "尚未备份"}</div><div className="stat-sub">{snapshots[0] ? `${snapshots[0].file_count} 文件` : "点击右上角执行首次快照"}</div></div>
            </div>

            <div className="card">
              <div className="card-header">
                <div>
                  <div className="card-title">实时同步动态日志</div>
                  <div className="card-sub">
                    {daemon?.syncing_now
                      ? "正在执行增量热快照与远端同步..."
                      : daemon?.pending_changes
                      ? `检测到 ${daemon.pending_changes} 处文件变更 (${daemon.last_changed_file ?? ""})，防抖静默后自动同步`
                      : `已实时监听 ${daemon?.watched_paths ?? 0} 个目录 · 最近自动同步：${daemon?.last_auto_sync ?? "等待变更"}`}
                  </div>
                </div>
                <span className={`badge ${daemon?.realtime_enabled ? "badge-ok" : ""}`}>
                  {daemon?.realtime_enabled ? "实时同步运行中" : "实时同步已暂停"}
                </span>
              </div>
              <table>
                <thead><tr><th>时间</th><th>触发方式</th><th>同步详情</th><th>状态</th></tr></thead>
                <tbody>
                  {(daemon?.recent_logs ?? []).length === 0 ? (
                    <tr><td colSpan={4} style={{ textAlign: "center", padding: 18 }}>实时监听已就绪，任意 IDE 会话发生变更后将自动防抖触发热快照并记录于此。</td></tr>
                  ) : (
                    (daemon?.recent_logs ?? []).map((log, i) => (
                      <tr key={i}>
                        <td className="mono">{log.timestamp}</td>
                        <td><span className="badge">{log.trigger === "realtime" ? "实时变更" : "定时调度"}</span></td>
                        <td>{log.detail}</td>
                        <td><span className={`badge ${log.success ? "badge-ok" : "badge-warn"}`}>{log.success ? "成功" : "待处理"}</span></td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>

            <div className="card">
              <div className="card-header"><div className="card-title">真实快照记录</div></div>
              <table>
                <thead><tr><th>快照 ID</th><th>创建时间</th><th>数据源</th><th>文件数</th><th>原始 → 压缩</th><th>状态</th></tr></thead>
                <tbody>
                  {snapshots.length === 0 ? (
                    <tr><td colSpan={6} style={{ textAlign: "center", padding: 24 }}>暂无快照记录，点击右上角「立即执行增量快照」即可创建首份热备份。</td></tr>
                  ) : (
                    snapshots.map((s) => (
                      <tr key={s.snapshot_id}>
                        <td className="mono">{s.snapshot_id}</td>
                        <td className="mono">{s.created_at}</td>
                        <td>{s.sources.join(", ")}</td>
                        <td className="mono">{s.file_count}</td>
                        <td className="mono">{formatBytes(s.raw_bytes)} → {formatBytes(s.compressed_bytes)}</td>
                        <td><span className="badge badge-ok">{s.status}</span></td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </>
        )}

        {/* VIEW 3: OFFLINE EXPLORER */}
        {nav === "explorer" && (
          <>
            <div className="page-header">
              <div>
                <div className="page-title">跨工具离线会话提取</div>
                <div className="page-desc">直接读取本地会话记录与 Artifacts，支持脱敏导出 Markdown</div>
              </div>
              <div className="header-actions">
                <span className={`badge ${daemon?.realtime_enabled ? "badge-ok" : ""}`}>
                  {daemon?.realtime_enabled ? "实时监听中 · 变更自动刷新" : "实时同步已暂停"}
                </span>
                <button className="btn btn-secondary" onClick={refreshAll}>刷新列表</button>
                <button className="btn btn-primary" onClick={handleExportMd} disabled={!selectedSession}>导出当前会话 Markdown</button>
              </div>
            </div>

            <div className="explorer-layout">
              <div className="pane">
                <div className="pane-head">
                  <input className="input" placeholder="全文检索标题、工具或项目..." value={searchQ} onChange={(e) => setSearchQ(e.target.value)} />
                  <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
                    {["all", "antigravity", "claude", "codex", "opencode"].map((t) => (
                      <button key={t} className={`seg-btn ${toolFilter === t ? "active" : ""}`} onClick={() => setToolFilter(t)}>
                        {t === "all" ? "全部" : t}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="session-items">
                  {filteredSessions.map((s) => (
                    <div key={s.id} className={`session-item ${selectedSession?.id === s.id ? "active" : ""}`} onClick={() => setSelectedSession(s)}>
                      <div style={{ display: "flex", justifyContent: "space-between" }}>
                        <span className="badge">{s.source_label}</span>
                        <span className="mono" style={{ fontSize: 11, color: "var(--text-muted)" }}>{formatBytes(s.size_bytes)}</span>
                      </div>
                      <div style={{ fontSize: 13, fontWeight: 600, margin: "4px 0", color: "var(--text-primary)" }}>{s.title}</div>
                      <div style={{ fontSize: 11, color: "var(--text-muted)" }}>{s.updated_at}</div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="pane">
                <div className="reader-head">
                  <div>
                    <div style={{ fontSize: 14.5, fontWeight: 600 }}>{selectedSession?.title ?? "请选择左侧会话"}</div>
                    <div className="mono" style={{ fontSize: 11, color: "var(--text-muted)", marginTop: 2 }}>
                      {selectedSession ? `${selectedSession.source_label} · ${selectedSession.path}` : ""}
                    </div>
                  </div>
                </div>
                <div className="reader-body">
                  {sessionDetail?.artifacts && sessionDetail.artifacts.length > 0 && (
                    <div className="sub-card">
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>归档产物 ({sessionDetail.artifacts.length})</div>
                      <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                        {sessionDetail.artifacts.map((a) => <span key={a} className="badge mono">{a}</span>)}
                      </div>
                    </div>
                  )}
                  {(sessionDetail?.messages ?? []).map((m, i) => (
                    <div key={i} className={`msg-box ${m.role === "user" ? "msg-user" : ""}`}>
                      <div style={{ fontSize: 11.5, fontWeight: 600, color: "var(--text-muted)", marginBottom: 6 }}>{m.role} · {m.timestamp}</div>
                      <div>{m.text}</div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </>
        )}

        {/* VIEW 4: SOURCES & CUSTOM HOT BACKUP */}
        {nav === "agents" && (
          <>
            <div className="page-header">
              <div>
                <div className="page-title">AI 工具数据源与热备份目录配置</div>
                <div className="page-desc">先设置「热备份存放目标目录」（备份文件写到这里），再勾选需要备份的 AI 工具与额外源目录</div>
              </div>
            </div>

            {/* Primary Backup Destination Card */}
            <div className="card" style={{ borderColor: "var(--accent)" }}>
              <div className="card-header">
                <div>
                  <div className="card-title">热备份存放目标目录（所有快照、去重块与可读 Markdown 将写入此目录）</div>
                  <div className="card-sub">
                    建议设置为非系统盘或移动硬盘路径（如 <span className="mono">I:\hotbackup2026</span>），防止系统盘损坏丢失记录
                  </div>
                </div>
                <span className="badge badge-info">备份输出位置</span>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <input
                  className="input mono"
                  style={{ flex: 1 }}
                  placeholder="输入备份存放目录，例如：I:\hotbackup2026"
                  value={vaultRootInput}
                  onChange={(e) => setVaultRootInput(e.target.value)}
                />
                <button
                  className="btn btn-accent"
                  disabled={backingUp}
                  onClick={async () => {
                    if (!vaultRootInput.trim()) return notify("请输入有效的备份存放目录");
                    setBackingUp(true);
                    try {
                      const [cfg, rec] = await apiSetVaultRootAndBackup(vaultRootInput.trim(), passphrase || undefined);
                      setConfig(cfg);
                      setSnapshots((prev) => [rec, ...prev]);
                      notify(`已写入 ${cfg.vault_root}：${rec.file_count} 个文件 + 可读 Markdown 索引！`);
                    } catch (e) {
                      notify("设置并备份失败: " + String(e));
                    } finally {
                      setBackingUp(false);
                    }
                  }}
                >
                  {backingUp ? "正在写入备份..." : "设为存放目录并立即备份"}
                </button>
              </div>
            </div>

            <div className="grid-3">
              {agents.map((a) => (
                <div key={a.id} className="sub-card">
                  <div className="sf-row">
                    <strong>{a.name}</strong>
                    <button className={`switch ${a.enabled ? "on" : ""}`} onClick={() => handleToggleAgent(a.id)} />
                  </div>
                  <div className="mono" style={{ fontSize: 11, color: "var(--text-muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{a.root_path}</div>
                  <div style={{ fontSize: 11.5, color: "var(--text-secondary)" }}>
                    {a.detected ? `已探测 · ${a.session_count} 会话 · ${formatBytes(a.size_bytes)}` : "本机未检测到安装"} · {a.storage_driver}
                  </div>
                </div>
              ))}
            </div>

            <div className="card">
              <div className="card-header"><div><div className="card-title">额外需要备份的自定义源目录（从这里读取文件并备份到上方目标目录）</div><div className="card-sub">例如私有 Agent 目录、项目 .dsh/ 或个人文档目录</div></div></div>
              <div style={{ display: "flex", gap: 8, marginBottom: 12 }}>
                <input className="input mono" style={{ flex: 1 }} placeholder="输入需要被备份的源目录，如 D:\finally2026\hajimi-chatbackup\docs" value={customDirInput} onChange={(e) => setCustomDirInput(e.target.value)} />
                <select className="input" value={customDirMode} onChange={(e) => setCustomDirMode(e.target.value)}>
                  <option value="realtime">实时变更热备 (防抖30s)</option>
                  <option value="scheduled">仅跟随定时同步</option>
                  <option value="both">实时热备 + 定时双保险</option>
                </select>
                <button className="btn btn-primary" onClick={handleAddCustomDir}>添加源目录</button>
              </div>
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                {(config?.custom_dirs ?? []).map((d) => (
                  <div key={d.id} className="row-card">
                    <div>
                      <div className="mono" style={{ fontWeight: 600 }}>{d.path}</div>
                      <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>源目录 · 模式：{d.mode} · {d.exists ? `目录正常 (${formatBytes(d.size_bytes)})` : "目录不存在"}</div>
                    </div>
                    <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                      <button
                        className="btn btn-secondary btn-sm"
                        onClick={async () => {
                          setVaultRootInput(d.path);
                          setBackingUp(true);
                          try {
                            const [cfg, rec] = await apiSetVaultRootAndBackup(d.path, passphrase || undefined);
                            setConfig(cfg);
                            setSnapshots((prev) => [rec, ...prev]);
                            notify(`已将 ${d.path} 设为热备存放目标并完成首次写入（${rec.file_count} 文件）`);
                          } catch (e) {
                            notify("切换失败: " + String(e));
                          } finally {
                            setBackingUp(false);
                          }
                        }}
                      >
                        改作备份存放目录
                      </button>
                      <button className="btn btn-secondary btn-sm" onClick={async () => { const c = await apiRemoveCustomDir(d.id); setConfig(c); notify("已移除源目录"); }}>移除</button>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </>
        )}

        {/* VIEW 5: TARGETS, E2EE & SCHEDULE */}
        {nav === "targets" && config && (
          <>
            <div className="page-header">
              <div>
                <div className="page-title">多端同步目标、零知识加密与定时调度</div>
                <div className="page-desc">支持本地外置盘、WebDAV (NAS/坚果云)、S3 / Cloudflare R2 并行同步与 AES-256-GCM 客户端加密</div>
              </div>
              <button className="btn btn-primary" onClick={async () => { await apiSaveConfig(config); notify("配置已保存至 ~/.hajimi-vault/config.json"); }}>保存配置</button>
            </div>

            <div className="grid-2-eq">
              <div className="card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                <div className="card-title">本地主仓库与端到端加密</div>
                <input className="input mono" value={config.vault_root} onChange={(e) => setConfig({ ...config, vault_root: e.target.value })} />
                <div className="row-card">
                  <div><div style={{ fontSize: 13, fontWeight: 600 }}>AES-256-GCM 零知识加密</div><div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>Argon2id 密钥派生，本地加密后再写入与上传</div></div>
                  <button className={`switch ${config.encryption.enabled ? "on" : ""}`} onClick={() => setConfig({ ...config, encryption: { ...config.encryption, enabled: !config.encryption.enabled } })} />
                </div>
                <div className="row-card">
                  <div><div style={{ fontSize: 13, fontWeight: 600 }}>生成 192-bit 恢复密钥</div><div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>用于新电脑/坏盘恢复时解密备份仓库</div></div>
                  <button className="btn btn-secondary btn-sm" onClick={async () => { const k = await apiGenerateRecoveryKey(); setRecoveryKeyPreview(k); notify("已生成新恢复密钥，请妥善离线保存"); }}>生成密钥</button>
                </div>
                {recoveryKeyPreview && <div className="sub-card mono" style={{ fontSize: 11.5, wordBreak: "break-all" }}>{recoveryKeyPreview}</div>}
                <div className="row-card">
                  <div><div style={{ fontSize: 13, fontWeight: 600 }}>导出 Markdown 自动脱敏</div><div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>屏蔽 OpenAI / Anthropic / Google / GitHub API Key 与私钥</div></div>
                  <button className={`switch ${config.redact_secrets ? "on" : ""}`} onClick={() => setConfig({ ...config, redact_secrets: !config.redact_secrets })} />
                </div>
              </div>

              <div className="card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                <div className="card-title">定时同步调度设置</div>
                <div className="sub-card">
                  <div className="sf-row">
                    <strong>定时同步频率</strong>
                    <button className={`switch ${config.schedule.scheduled_enabled ? "on" : ""}`}
                      onClick={() => setConfig({ ...config, schedule: { ...config.schedule, scheduled_enabled: !config.schedule.scheduled_enabled } })} />
                  </div>
                  <select className="input" value={config.schedule.preset} onChange={(e) => setConfig({ ...config, schedule: { ...config.schedule, preset: e.target.value } })}>
                    <option value="every30m">每 30 分钟增量同步</option>
                    <option value="every1h">每 1 小时增量同步</option>
                    <option value="daily23">每日 23:30 定点同步</option>
                    <option value="custom">自定义 Cron 表达式</option>
                  </select>
                  {config.schedule.preset === "custom" && (
                    <input className="input mono" value={config.schedule.cron_expr} onChange={(e) => setConfig({ ...config, schedule: { ...config.schedule, cron_expr: e.target.value } })} />
                  )}
                </div>
                <div className="sub-card">
                  <div className="sf-row">
                    <strong>实时变更热备（防抖秒数）</strong>
                    <button className={`switch ${config.schedule.realtime_enabled ? "on" : ""}`}
                      onClick={() => setConfig({ ...config, schedule: { ...config.schedule, realtime_enabled: !config.schedule.realtime_enabled } })} />
                  </div>
                  <input className="input mono" type="number" value={config.schedule.debounce_seconds}
                    onChange={(e) => setConfig({ ...config, schedule: { ...config.schedule, debounce_seconds: parseInt(e.target.value) || 30 } })} />
                </div>
              </div>
            </div>

            <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div className="card-header" style={{ marginBottom: 0 }}>
                <div className="card-title">添加 3-2-1 远程 / 异地同步目标（WebDAV / S3 / R2 / 外置盘）</div>
              </div>
              <div className="grid-4">
                <input className="input" placeholder="目标名称，如 群晖 NAS" value={newTarget.name} onChange={(e) => setNewTarget({ ...newTarget, name: e.target.value })} />
                <select className="input" value={newTarget.kind} onChange={(e) => setNewTarget({ ...newTarget, kind: e.target.value as "local" | "webdav" | "s3" })}>
                  <option value="webdav">WebDAV (NAS/网盘)</option>
                  <option value="s3">S3 / Cloudflare R2</option>
                  <option value="local">本地 / 外置移动硬盘</option>
                </select>
                <input className="input mono" placeholder="Endpoint URL 或本地路径" value={newTarget.endpoint} onChange={(e) => setNewTarget({ ...newTarget, endpoint: e.target.value })} />
                <input className="input mono" placeholder={newTarget.kind === "s3" ? "Bucket 名称" : "用户名 / AccessKey"} value={newTarget.kind === "s3" ? newTarget.bucket : newTarget.username}
                  onChange={(e) => setNewTarget(newTarget.kind === "s3" ? { ...newTarget, bucket: e.target.value } : { ...newTarget, username: e.target.value })} />
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {newTarget.kind === "s3" && <input className="input mono" placeholder="AccessKey ID" value={newTarget.username} onChange={(e) => setNewTarget({ ...newTarget, username: e.target.value })} />}
                {newTarget.kind !== "local" && <input className="input mono" type="password" style={{ flex: 1 }} placeholder="密码 / SecretAccessKey" value={newTarget.secret} onChange={(e) => setNewTarget({ ...newTarget, secret: e.target.value })} />}
                <button className="btn btn-primary" onClick={handleAddRemoteTarget}>添加同步目标</button>
              </div>

              {config.remote_targets.map((t) => (
                <div key={t.id} className="row-card">
                  <div>
                    <div style={{ fontSize: 13, fontWeight: 600 }}>{t.name} <span className="badge" style={{ marginLeft: 6 }}>{t.kind.toUpperCase()}</span></div>
                    <div className="mono" style={{ fontSize: 11, color: "var(--text-muted)" }}>{t.endpoint} {t.bucket ? `/ ${t.bucket}` : ""}</div>
                  </div>
                  <div style={{ display: "flex", gap: 8 }}>
                    <button className="btn btn-secondary btn-sm" onClick={async () => { try { const msg = await apiTestRemoteTarget(t); notify(msg); } catch (e) { notify(String(e)); } }}>测试连接</button>
                    <button className="btn btn-secondary btn-sm" onClick={async () => { const c = await apiRemoveRemoteTarget(t.id); setConfig(c); notify("已删除目标"); }}>删除</button>
                  </div>
                </div>
              ))}
            </div>
          </>
        )}

        {/* VIEW 6: RECOVERY */}
        {nav === "recovery" && (
          <>
            <div className="page-header">
              <div>
                <div className="page-title">坏盘 / 新机灾备恢复向导</div>
                <div className="page-desc">支持「离线提取可读工程包 (含 index.html)」与「原生还原 + 跨机工作区路径重写」双模式</div>
              </div>
            </div>

            <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
              <div className="grid-2-eq">
                <div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 6 }}>恢复模式</div>
                  <div className="seg-group">
                    <button className={`seg-btn ${restoreMode === "extract" ? "active" : ""}`} onClick={() => setRestoreMode("extract")}>模式 A：离线工程提取 (含 HTML 索引)</button>
                    <button className={`seg-btn ${restoreMode === "native" ? "active" : ""}`} onClick={() => setRestoreMode("native")}>模式 B：原生目录还原 + 路径重写</button>
                  </div>
                </div>
                <div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginBottom: 6 }}>恢复目标目录</div>
                  <input className="input mono" style={{ width: "100%" }} value={restoreTarget} onChange={(e) => setRestoreTarget(e.target.value)} />
                </div>
              </div>

              <div className="grid-3">
                <input className="input" type="password" placeholder="若快照已加密，请输入恢复口令" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
                <input className="input mono" placeholder="旧路径前缀（可选重写，如 D:\old\）" value={oldPathPrefix} onChange={(e) => setOldPathPrefix(e.target.value)} />
                <input className="input mono" placeholder="新路径前缀（如 E:\new\）" value={newPathPrefix} onChange={(e) => setNewPathPrefix(e.target.value)} />
              </div>
            </div>

            <div className="card">
              <div className="card-header"><div className="card-title">可用历史快照列表</div></div>
              <table>
                <thead><tr><th>快照 ID</th><th>时间</th><th>加密</th><th>文件数</th><th>体积</th><th>操作</th></tr></thead>
                <tbody>
                  {snapshots.length === 0 ? (
                    <tr><td colSpan={6} style={{ textAlign: "center", padding: 24 }}>暂无快照，请先在「灾备概览」中创建快照。</td></tr>
                  ) : (
                    snapshots.map((s) => (
                      <tr key={s.snapshot_id}>
                        <td className="mono">{s.snapshot_id}</td>
                        <td className="mono">{s.created_at}</td>
                        <td><span className={`badge ${s.encrypted ? "badge-info" : ""}`}>{s.encrypted ? "AES-256-GCM" : "明文压缩"}</span></td>
                        <td className="mono">{s.file_count}</td>
                        <td className="mono">{formatBytes(s.compressed_bytes)}</td>
                        <td><button className="btn btn-accent btn-sm" onClick={() => handleRestore(s.snapshot_id)}>执行恢复</button></td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </>
        )}
      </main>

      {tooltip && (
        <div className="chart-tooltip" style={{ left: tooltip.x, top: tooltip.y }}>
          <div className="chart-tooltip-title">{tooltip.title}</div>
          <div className="chart-tooltip-val">{tooltip.value}</div>
          {tooltip.sub && <div className="chart-tooltip-sub">{tooltip.sub}</div>}
        </div>
      )}

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
