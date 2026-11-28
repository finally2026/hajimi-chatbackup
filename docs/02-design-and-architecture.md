# Hajimi ChatBackup（AI Dev Vault）— 产品需求与技术开发文档

> **版本**：v1.2.0-draft（全栈 AI IDE / CLI / Harness 统一适配版）  
> **适用平台**：Windows 10/11、macOS 13+、Linux  
> **支持生态**：Antigravity、Cursor、OpenCode、Claude Code、Codex、VS Code（Copilot / Cline / Roo Code）、Trae、WorkBuddy / CodeBuddy、MiniCode、DeepSeek Harness、通用 Agent Harness，以及基于 YAML/JSON 规则的自定义插件扩展。

---

## 一、产品需求规格（PRD）

### 1.1 核心用户场景
1. **多端静默容灾守护**：应用驻留系统托盘，自动扫描并识别本机已安装的所有 AI 编程工具（Antigravity、Codex、Claude、VS Code、Trae、WorkBuddy 等），按各自适配器策略执行 WAL 安全的热快照并增量同步至 3-2-1 容灾目标（本地外置盘/NAS + S3/R2/WebDAV/私有 Git）。
2. **电脑宕机 / 硬盘损坏后的跨工具统一提取**：在新电脑连接备份源并输入恢复密钥，无需安装任何原 IDE/CLI，即可在内置**离线工程阅读器**中**跨所有 AI 工具**全文检索历史对话、查看思维链与产物，一键导出为 Markdown / HTML / 便携工程 ZIP 包。
3. **新机按需还原与路径重写**：支持勾选指定工具（例如仅还原 Antigravity + Claude Code）或指定项目进行还原，自动执行**跨 OS / 跨盘符工作区路径重写**与索引一致性重建。
4. **敏感信息防护与零知识加密**：内置敏感凭证脱敏引擎（API Key、Bearer Token、私钥、数据库连接串）与本地 AES-256-GCM 零知识加密。

### 1.2 功能模块清单

| 模块 | 核心功能 | 优先级 |
| :--- | :--- | :---: |
| **多端 Agent 自动发现** | 启动自动探测本机 Antigravity / Cursor / OpenCode / Claude / Codex / VS Code / Trae / WorkBuddy / CodeBuddy / MiniCode / DeepSeek Harness 等目录 | P0 |
| **指定目录热备份** | 支持用户手动指定任意自定义目录（如私有 Agent 目录、项目 `.harness/`、工程文档库）纳入实时热备份；自动识别目录内 SQLite 文件走 WAL 热备，普通文件以只读共享模式（Windows `FILE_SHARE_READ \| WRITE \| DELETE`）免锁热拷贝 | P0 |
| **定时同步与多模式调度** | 支持「文件变更防抖热备 + 固定间隔 / Cron 定时同步 + 插盘/开机补跑」三合一调度，支持低电量暂停与上传带宽限速 | P0 |
| **WAL 安全原子快照** | 对 SQLite 类目标（Antigravity `.db`、Cursor/Trae/VS Code `state.vscdb`、OpenCode `opencode.db`）采用 SQLite Online Backup API 热拷贝；对 JSONL/Zstd-JSONL/目录类采用原子快照读取 | P0 |
| **统一中间模型（USIR）与 FTS5 检索** | 将各工具异构会话统一解析为标准 USIR（Unified Session IR），支持跨工具、跨项目毫秒级全文检索 | P0 |
| **智能过滤与增量去重** | 按工具预设排除规则（`cache/`、`.sandbox*`、`telemetry/`、`binaries/`、`scratch/`）；SHA-256 内容寻址去重 + Zstd 压缩 | P0 |
| **端到端加密与脱敏** | Argon2id 密钥派生 + AES-256-GCM 加密；导出/上传前可选正则+高熵值敏感凭证脱敏 | P0 |
| **多端存储适配器** | 本地目录/移动硬盘（支持插盘自动备份）、S3/R2/OSS、WebDAV（坚果云/NAS/Nextcloud）、私有 Git | P0 |
| **坏盘/新机恢复向导** | 校验备份完整性（SHA-256）、支持「全工具统一离线提取」与「按工具原生还原（含路径映射重写）」双模式 | P1 |
| **Token、模型用量与费用评估** | 自动解析各工具会话中的模型 ID 与 Token 字段（Input / Output / Cache Read / Cache Write / Reasoning），提供 **5 指标开发成就概览**（累计 Token / 峰值 / 最长任务用时 / 最长与当前连续天数）、**年度 Token 活动点阵热力图**（每天/每周/累计）、**24 小时开发时段分布统计**、**多维用量历史分析**（按功能：主聊天/子智能体/自动审核；按模型；按工具界面；按项目）、**可展开单会话用量排行**，以及 **USD/CNY 等效费用评估、订阅 ROI 对比与自定义单价表** | P1 |

---

## 二、多端 AI 工具本地数据结构全景解析

基于本机实测与主流工具存储规范，内置 **12 类原生适配器**（覆盖 IDE、CLI Agent 与 Agent Harness），并支持自定义 YAML 规则扩展：

| AI 工具 / IDE / Harness | 默认本地根目录（Windows / macOS / Linux） | 核心备份资产（Include） | 存储格式与驱动 | 默认排除目录（Exclude） |
| :--- | :--- | :--- | :--- | :--- |
| **Antigravity** | `~/.gemini/antigravity/` | `conversations/*.db`, `brain/<uuid>/`（Artifacts + `transcript*.jsonl`）, `annotations/*.pbtxt`, `chapter_titles/`, `conversation_summaries.db` | SQLite (WAL) + JSONL + Pbtxt | `cache/`, `crashes/`, `log/`, `bin/`, `brain/*/scratch/` |
| **Cursor** | Win: `%APPDATA%\Cursor\User\` & `~/.cursor/`<br>Mac: `~/Library/Application Support/Cursor/User/` | `globalStorage/state.vscdb`（`cursorDiskKV`: `composerData:*`, `bubbleId:*`）, `workspaceStorage/<hash>/state.vscdb`, `workspace.json` | SQLite (WAL / VSCDB) | `Cache/`, `CachedData/`, `logs/`, `Crashpad/` |
| **OpenCode** | `~/.local/share/opencode/`<br>Win 可选: `%APPDATA%\opencode\` | `opencode.db`（`project` / `session` / `message` / `part` 表）及旧版 `storage/` JSON | SQLite (WAL) / JSON | `log/`, `cache/`, `tmp/` |
| **Claude Code** | `~/.claude/` | `projects/`, `sessions/`, `backups/`, `.claude.json`, `settings.json` | JSONL + JSON | `cache/`, `telemetry/` |
| **OpenAI Codex** | `~/.codex/` | `sessions/`, `history.jsonl`, `generated_images/`, `ambient-suggestions/` | JSONL + Media | `.sandbox*`, `cache/`, `.tmp/`, `node_repl/` |
| **VS Code (Copilot / Cline / Roo)** | Win: `%APPDATA%\Code\User\`<br>Mac: `~/Library/Application Support/Code/User/` | `workspaceStorage/<hash>/chatSessions/*.json`, `state.vscdb`, `globalStorage/saoudrizwan.claude-dev/`, `rooveterinaryinc.roo-cline/` | SQLite + JSON | `Cache/`, `CachedData/`, `logs/` |
| **Trae IDE** | Win: `%APPDATA%\Trae\User\`<br>Mac: `~/Library/Application Support/Trae/User/` | `workspaceStorage/<hash>/state.vscdb`（`memento/icube-ai-agent-storage`）, `globalStorage/state.vscdb` | SQLite (WAL / VSCDB) | `Cache/`, `Crashpad/`, `logs/` |
| **WorkBuddy** | `~/.workbuddy/` | `artifact-index/`, `blobs/`, `changes-detail/`, `changes-index/`, `clipboard-images/`, `audit-log/` | Blobs + JSON Index | `cache/`, `binaries/`, `appearance-resources/` |
| **CodeBuddy** | `~/.codebuddy/` | `sessions/`, `projects/`, `local_storage/`, `shell-snapshots/`, `workspace/` | JSON/SQLite + Dir | `logs/`, `diagnostics/` |
| **MiniCode** | `~/.mini-code/` | `projects/`（含父链与压缩边界的 JSONL 事件流）, 配置文件 | JSONL | `cache/`, `tmp/` |
| **DeepSeek Harness** | `~/.dsh/sessions/` 或项目级 `.dsh/sessions/`（支持用户自定义配置路径） | `*.jsonl.zstd`（`@deepseek-ai/dsh-session-persistence-jsonl` 追加压缩日志）与会话元数据 | Zstd-JSONL | `*.tmp`, `cache/` |
| **通用 Agent Harness** | `~/.harness/` 及已注册工作区下的 `.harness/`、`.dsh/`、`.agent-sessions/` | 会话轨迹（JSONL / SQLite）、工具调用日志与执行产物 | 混合驱动（自动嗅探） | `node_modules/`, `cache/`, `sandbox/` |
| **自定义插件扩展** | 用户自定义路径或 `~/.agent-adapters/*.yaml` | 按声明式 glob + 解析器类型（`sqlite_vscdb` / `sqlite_relational` / `jsonl` / `zstd_jsonl` / `raw_dir`）动态接入 | 插件化配置 | 自定义 glob 排除规则 |

### 2.1 统一适配器接口（Rust `AgentAdapter` Trait）与 USIR 模型

为避免为每个新工具硬编码重复逻辑，后端采用**插件化适配器架构**：

```rust
pub trait AgentAdapter: Send + Sync {
    /// 适配器唯一标识，如 "antigravity" | "codex" | "claude" | "vscode" | "trae" | "workbuddy"
    fn id(&self) -> &'static str;
    /// 自动探测本机安装路径
    fn discover(&self) -> Vec<PathBuf>;
    /// 执行安全快照（SQLite 自动走 Online Backup API，JSONL/目录走一致性拷贝）
    fn snapshot(&self, source: &Path, staging_dir: &Path) -> Result<RawSnapshot>;
    /// 解析为统一中间表示（USIR），供离线阅读器与 FTS5 跨工具搜索
    fn parse_to_usir(&self, staging_dir: &Path) -> Result<Vec<UnifiedSession>>;
    /// 将原始快照还原到目标机器，并执行工作区路径重写
    fn restore(&self, raw_dir: &Path, target_root: &Path, path_map: &HashMap<String, String>) -> Result<()>;
}
```

**统一会话中间表示（USIR）**：所有工具的会话在索引层统一映射为 `{ source_tool, session_id, title, project_path, updated_at, messages: [{ role, thinking, content, tool_calls, timestamp }], artifacts: [{ name, rel_path, mime }] }`，实现**一次构建阅读器，全工具通用离线提取**。

### 2.2 关键技术约束与应对
1. **SQLite WAL 一致性风险**（Antigravity / Cursor / OpenCode / Trae / VS Code）：使用 `rusqlite::backup::Backup`（SQLite Online Backup API）在只读事务下热拷贝至临时暂存区，确保 100% 事务一致性且不阻塞任何 IDE 正常使用。
2. **自定义目录免锁热备份机制**：
   - 用户可任意指定本机目录（如自建 Harness 目录、项目 `.specstory/`、个人知识库等）并配置独立排除规则（`.gitignore` / glob 语法）。
   - 备份引擎自动嗅探目录内文件类型：遇到 `.db` / `.sqlite` / `.vscdb` 自动切换至 SQLite Online Backup API；遇到正在被其他进程打开的普通文件，在 Windows 下以 `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE` 共享读模式快照（必要时支持调用 VSS 卷影复制兜底），真正实现**不停机、不关闭 IDE 的热备份**。
3. **定时同步调度引擎（Scheduler）**：
   - 基于 Rust `tokio-cron-scheduler` + `notify` 文件监听器实现三轨协同调度：
     - **实时防抖热备**：监听到变更后等待静默窗口（可配 `15s` / `30s` / `60s`）触发增量快照。
     - **定时同步（Interval / Cron）**：支持按固定周期（每 15 分钟 / 30 分钟 / 1 小时 / 6 小时）、每日定点（如 `23:30`）或标准 5 位 Cron 表达式（如 `0 */2 * * *`）自动执行增量同步与远端一致性校验。
     - **事件补偿触发**：支持电脑休眠唤醒补跑错过的定时任务、外置移动硬盘插入自动冷备、以及笔记本低电量（<20%）/ 带宽限速保护。
4. **元数据双通道采集**：对于 Antigravity 运行时可选调用本地 `ConversationService` HTTP API 获取最新状态，离线自动降级读取本地 `.db` 与 `.pbtxt`；对于 Cursor / VS Code / Trae 则自动解析 `workspace.json` 以还原 `<hash>` 目录对应的真实项目路径。

---

## 三、系统总体架构设计

### 3.1 技术栈选型

| 层级 | 选型方案 | 选型理由 |
| :--- | :--- | :--- |
| **桌面框架** | **Tauri v2** | 相比 Electron 内存占用降低 80%+（常驻托盘仅 ~25MB），安装包 <15MB，原生系统托盘与开机自启支持极佳。 |
| **后端核心** | **Rust** | 原生高性能文件监听（`notify`）、零依赖 SQLite Online Backup（`rusqlite`）、工业级加密（`aes-gcm` + `argon2`）与压缩（`zstd`）。 |
| **前端界面** | **React 19 + TypeScript + Tailwind CSS + Lucide Icons** | 开发效率高，组件生态成熟，配合 Markdown/代码高亮渲染器（`shiki` / `react-markdown`）提供极佳的离线阅读体验。 |
| **本地索引库** | **SQLite + FTS5** | 为历史会话建立本地全文倒排索引（支持中文分词 `jieba`/trigram），实现毫秒级跨数百个会话的工程记录搜索。 |
| **云存储抽象** | **Apache OpenDAL (Rust)** | 一套统一 Rust API 无缝对接 Local FS、S3/R2/OSS、WebDAV、SFTP、OneDrive 等 30+ 存储后端。 |

### 3.2 系统架构图

```mermaid
flowchart TB
    subgraph SOURCES["本机多端 AI 开发工具数据源 (自动探测 + 自定义扩展)"]
        S1["Antigravity (~/.gemini/antigravity)"]
        S2["Claude Code (~/.claude) & Codex (~/.codex)"]
        S3["VS Code & Trae (workspaceStorage / state.vscdb)"]
        S4["WorkBuddy & CodeBuddy (~/.workbuddy / ~/.codebuddy)"]
        S5["自定义 YAML 插件 (Cursor / Windsurf / Gemini CLI...)"]
    end

    subgraph CORE["Hajimi ChatBackup Rust 核心引擎 (Tauri Backend)"]
        ADAPT["插件化 AgentAdapter 适配层 & USIR 统一解析器"]
        WATCH["多目录文件监听器 & 定时调度器"]
        SNAP["WAL 安全快照引擎 (rusqlite Backup API)"]
        REDACT["敏感凭证脱敏引擎 (Regex + Entropy)"]
        DEDUP["内容寻址去重 (SHA-256) + Zstd 压缩"]
        CRYPTO["零知识加密层 (Argon2id + AES-256-GCM)"]
        INDEX["跨工具 FTS5 全文检索引擎"]
        SYNC["OpenDAL 多端同步调度器"]
        RECOVER["按工具灾备恢复 & 路径重写引擎"]
    end

    subgraph TARGETS["3-2-1 容灾存储目标"]
        T1["本地外置盘 / USB 移动硬盘"]
        T2["S3 / Cloudflare R2 / 阿里云 OSS"]
        T3["WebDAV / NAS / Nextcloud"]
        T4["私有 Git 仓库 (全工具统一 Markdown 镜像)"]
    end

    subgraph UI["Tauri 前端工作台 (React + TS)"]
        U1["多端灾备概览仪表盘"]
        U2["跨工具离线工程阅读器 & 导出器"]
        U3["Agent 适配器与安全策略管理"]
        U4["坏盘/新机选择性恢复向导"]
    end

    S1 & S2 & S3 & S4 & S5 --> ADAPT --> WATCH --> SNAP
    SNAP --> REDACT --> DEDUP --> CRYPTO --> SYNC
    ADAPT --> INDEX
    SYNC --> T1 & T2 & T3 & T4
    T1 & T2 & T3 & T4 --> RECOVER --> SOURCES
    CORE <--> UI
```

---

## 四、核心引擎与数据格式设计

### 4.1 备份仓库存储结构（Content-Addressable Vault）

采用类 Restic / Git 的**内容寻址对象存储**结构，天然支持跨快照去重、增量同步与断电防损坏（原子写入）：

```text
<VaultRoot>/
├── vault.config.json          # 仓库版本、加密参数（Argon2id salt/cost，不含明文密钥）
├── snapshots/
│   ├── 2026-11-28T10-00-00Z_<id>.snap.enc   # 加密后的快照清单（Manifest）
│   └── 2026-11-28T11-30-00Z_<id>.snap.enc
├── blobs/
│   ├── ab/
│   │   └── ab3f9c...71e2.zst.enc            # 经 Zstd 压缩 + AES-256-GCM 加密的去重数据块
│   └── ...
└── readable_mirror/           # [可选明文/Git轨] 自动渲染好的 Markdown 工程文档树
    └── <project-name>/
        └── 2026-11-28_<session-title>/
            ├── transcript.md
            └── artifacts/
```

### 4.2 快照清单（Snapshot Manifest）Schema

```json
{
  "schema_version": "1.0",
  "snapshot_id": "snap_20261128_113000_a8f1",
  "created_at": "2026-11-28T11:30:00+08:00",
  "machine_info": {
    "hostname": "DEV-WORKSTATION-01",
    "os": "windows",
    "source_root": "C:\\Users\\Administrator\\.gemini\\antigravity"
  },
  "stats": {
    "total_sessions": 340,
    "changed_sessions": 3,
    "raw_bytes": 2480123456,
    "dedup_compressed_bytes": 412345678
  },
  "sessions": [
    {
      "conversation_id": "d46f34ee-a3cb-49e0-adc5-586da1b5adf6",
      "title": "Antigravity 会话备份应用调研与原型设计",
      "project_path": "d:\\finally2026\\hajimi-chatbackup",
      "tags": ["architecture", "backup"],
      "updated_at": "2026-11-28T11:45:00+08:00",
      "redacted": true,
      "files": [
        {
          "rel_path": "conversations/d46f34ee-a3cb-49e0-adc5-586da1b5adf6.db",
          "sha256": "e3b0c442...",
          "size": 3145728,
          "blob_ref": "e3/e3b0c442...zst.enc"
        }
      ]
    }
  ]
}
```

### 4.3 备份与灾备恢复时序

```mermaid
sequenceDiagram
    participant W as Watcher/Scheduler
    participant S as WAL Snapshotter
    participant R as Redactor & Crypto
    participant T as Remote Vault (S3/NAS/USB)

    W->>S: 检测到会话变更 (Debounce 30s)
    S->>S: 检查 Antigravity 活跃状态
    S->>S: SQLite Online Backup API 热拷贝 .db 至 Staging
    S->>S: 扫描 brain/<uuid> 与 annotations/*.pbtxt
    S->>R: 计算 SHA-256，筛选增量变更文件
    opt 开启脱敏
        R->>R: 对 transcript.jsonl / Artifacts 执行密钥正则与熵值脱敏
    end
    R->>R: Zstd 压缩 + AES-256-GCM 加密
    R->>T: 上传新增 Blob (幂等覆盖)
    R->>T: 原子写入 Snapshot Manifest
    T-->>W: 校验成功，更新本地状态与托盘提示
```

### 4.4 本地索引数据库设计（SQLite + FTS5）

用于支撑离线阅读器在 300+ 会话中的瞬时搜索：

```sql
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,              -- "<source_tool>:<native_session_id>"
    source_tool TEXT NOT NULL,        -- antigravity | codex | claude | vscode | trae | workbuddy | codebuddy | custom
    native_session_id TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT,
    project_path TEXT,
    tags_json TEXT,
    created_at TEXT,
    updated_at TEXT,
    artifact_count INTEGER DEFAULT 0,
    total_bytes INTEGER DEFAULT 0,
    last_snapshot_id TEXT
);

CREATE INDEX idx_sessions_tool_updated ON sessions(source_tool, updated_at DESC);

CREATE VIRTUAL TABLE sessions_fts USING fts5(
    id UNINDEXED,
    source_tool UNINDEXED,
    title,
    summary,
    transcript_text,
    artifacts_text,
    tokenize='trigram'
);

-- Token 与模型用量事件表（支持按日/时段/功能/模型/工具/项目/会话多维聚合）
CREATE TABLE usage_events (
    event_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    source_tool TEXT NOT NULL,
    project_path TEXT,
    feature_type TEXT DEFAULT 'chat', -- chat（主聊天）| subagent（子智能体）| agent_created | auto_review | summary
    model_id TEXT NOT NULL,           -- 如 gemini-3.1-pro / claude-sonnet-4 / gpt-5-codex / deepseek-r1
    input_tokens INTEGER DEFAULT 0,
    output_tokens INTEGER DEFAULT 0,
    cache_read_tokens INTEGER DEFAULT 0,
    cache_write_tokens INTEGER DEFAULT 0,
    reasoning_tokens INTEGER DEFAULT 0,
    duration_seconds INTEGER DEFAULT 0, -- 单次任务/轮次持续开发时长
    hour_of_day INTEGER,                -- 0..23，用于 24 小时开发时间段统计
    estimated_cost_usd REAL DEFAULT 0.0,
    accuracy_mode TEXT DEFAULT 'exact', -- exact（原生日志提取）| estimated（本地 tokenizer 估算）
    recorded_at TEXT NOT NULL
);

CREATE INDEX idx_usage_time_model ON usage_events(recorded_at, model_id);
CREATE INDEX idx_usage_tool_project ON usage_events(source_tool, project_path);
CREATE INDEX idx_usage_hour_feature ON usage_events(hour_of_day, feature_type);

-- 可自定义模型单价表（USD / 1M tokens）
CREATE TABLE model_pricing (
    model_pattern TEXT PRIMARY KEY,
    input_per_1m REAL NOT NULL,
    output_per_1m REAL NOT NULL,
    cache_read_per_1m REAL DEFAULT 0.0,
    updated_at TEXT
);
```

---

## 五、安全与隐私架构

1. **零知识端到端加密（Zero-Knowledge E2EE）**：
   - 首次初始化生成 256-bit 主密钥（Master Key），并导出 **24 词助记词 / Recovery Key 文件**（提示用户打印或存入密码管理器）。
   - 用户口令经 `Argon2id`（高内存抗暴力破解）派生 KEK 包装 Master Key；每个 Blob 使用随机 96-bit Nonce 进行 `AES-256-GCM` 认证加密，防止云端篡改与窃听。
2. **敏感信息脱敏（Secret Redaction）**：
   - 针对「导出可读 Markdown」或「同步到团队/Git 仓库」场景，内置规则库自动检测并替换：AWS/GCP/OpenAI/Gemini API Key、GitHub PAT、JWT、RSA/SSH Private Key、`password=`/`secret=` 键值对，替换为 `[REDACTED:<TYPE>]`。
3. **完整性自检（Bit-Rot Protection）**：
   - 定期自动抽检或全量校验远程 Blob 的 SHA-256 与 GCM Auth Tag，发现静默坏块时立即告警并利用多端副本自愈。

---

## 六、项目目录规划与开发路线图

### 6.1 推荐工程目录结构
```text
hajimi-chatbackup/
├── src-tauri/                 # Rust 后端
│   ├── src/
│   │   ├── agy_discovery.rs   # Antigravity 目录扫描与 pbtxt/db 解析
│   │   ├── wal_snapshot.rs    # SQLite Online Backup API 热快照
│   │   ├── redactor.rs        # 敏感凭证脱敏引擎
│   │   ├── vault_crypto.rs    # Argon2id + AES-256-GCM + Zstd
│   │   ├── sync_engine.rs     # OpenDAL 多端同步（Local/S3/WebDAV/Git）
│   │   ├── restorer.rs        # 坏盘恢复、路径重写与 MD/HTML/ZIP 导出
│   │   └── fts_index.rs       # 本地 FTS5 索引构建与查询
├── src/                       # React + TS 前端
│   ├── pages/
│   │   ├── Dashboard.tsx      # 灾备健康度与实时状态
│   │   ├── Explorer.tsx       # 离线工程记录阅读器
│   │   ├── Targets.tsx        # 多端存储目标与策略配置
│   │   └── RecoveryWizard.tsx # 坏盘/新机恢复向导
├── docs/                      # 调研与开发文档
└── prototype/                 # 交互式高保真原型
```

### 6.2 分阶段开发路线图（Roadmap）

- **Phase 1 — MVP 核心备份与离线提取（第 1~3 周）**
  - 完成 `~/.gemini/antigravity` 自动发现、WAL 安全快照、SHA-256 去重与 Zstd 压缩。
  - 实现本地目录 / 外置移动硬盘目标同步。
  - 完成内置离线会话阅读器（支持 `transcript.jsonl` + Artifacts 预览）与 Markdown/ZIP 导出。
- **Phase 2 — 3-2-1 异地容灾与加密安全（第 4~6 周）**
  - 集成 OpenDAL 支持 S3/R2、WebDAV/NAS、私有 Git 自动同步。
  - 上线 AES-256-GCM 零知识加密、Recovery Key 导出与敏感信息脱敏引擎。
  - 完善系统托盘常驻、文件变更自动防抖增量备份与断网断点续传。
- **Phase 3 — 完整灾备还原与生态增强（第 7~8 周）**
  - 上线图形化「坏盘/新机恢复向导」，支持跨 OS / 跨盘符工作区路径映射重写与索引重建。
  - 支持在线调用 `ConversationService` API 进行精准状态感知；支持导出便携单文件 HTML 离线归档包。
