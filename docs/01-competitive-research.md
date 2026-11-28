# 多端 AI 开发会话灾备应用 — 同类产品调研报告

> **项目代号**：Hajimi ChatBackup（AI Dev Vault）  
> **调研日期**：2026-11-28  
> **核心目标**：面向多工具协同的 AI 开发者，统一备份 **Antigravity、Cursor、OpenCode、Claude Code、Codex、VS Code（Copilot / Cline / Roo Code）、Trae、WorkBuddy / CodeBuddy、MiniCode、DeepSeek Harness 及通用 Agent Harness** 等主流 IDE 与 CLI/Harness 工具的会话记录，解决「电脑无法启动 / 硬盘损坏 / 系统重装 / 跨设备迁移」场景下，历史工程记录、产物文档与代码上下文的**无损灾备与离线统一提取**问题。

---

## 一、调研背景与核心痛点

现代 AI 开发者通常会在 **Antigravity、Cursor、OpenCode、Claude Code、Codex、VS Code、Trae、WorkBuddy / CodeBuddy、MiniCode、DeepSeek Harness** 等多款 IDE 与 Agent Harness 间频繁切换。通过实测探查本机环境，这些工具的会话资产高度碎片化，且底层存储格式横跨 5 大异构体系：

1. **Antigravity**（`~/.gemini/antigravity/`）：`conversations/<uuid>.db`（独立 SQLite）+ `brain/<uuid>/`（Artifacts 与 `transcript.jsonl`）+ `conversation_summaries.db`（WAL 模式）。
2. **Cursor / VS Code / Trae 系**（`%APPDATA%\<IDE>\User\`）：SQLite `state.vscdb`（如 Cursor 的 `globalStorage/state.vscdb` `cursorDiskKV`、Trae 的 `memento/icube-ai-agent-storage`）、Copilot `chatSessions/*.json` 与 Cline/Roo 扩展数据。
3. **OpenCode**（`~/.local/share/opencode/opencode.db`）：关系型 SQLite（`project` / `session` / `message` / `part` 表）及早期 JSON 目录。
4. **Claude Code / OpenAI Codex / MiniCode**（`~/.claude/`、`~/.codex/`、`~/.mini-code/`）：按项目组织的追加式 JSONL 事件流。
5. **DeepSeek Harness / 通用 Agent Harness / WorkBuddy**（`~/.dsh/sessions/`、`~/.workbuddy/`、`~/.codebuddy/` 及项目内 `.harness/`）：含 `.jsonl.zstd` 压缩日志、内容块 `blobs/` 与 `changes-detail/` 变更索引。

**当前开发者的四大核心痛点**：
- **多端碎片化与容灾缺失**：会话分散在 6~8 个不同目录，全都在系统盘；一旦电脑无法启动或 SSD 损坏，跨多个 Agent 积累数月的架构决策、排错记录与工程资产瞬间清零。
- **格式异构、热备份易损坏**：同时存在 SQLite WAL 数据库（Antigravity / Trae / VS Code）、流式 JSONL（Claude / Codex）与内容块/目录树（WorkBuddy / Brain），直接拷贝网盘极易损坏数据库或漏掉关键索引。
- **跨工具检索困难**：开发者常记不清“上周那个 Nginx 502 排查是在 Antigravity、Claude 还是 Codex 里聊的”，缺少统一的离线工程知识库视图。
- **强依赖原客户端**：坏盘后即使找回 `.db` / `.vscdb` 文件，脱离对应 IDE 也无法阅读；跨机还原时工作区绝对路径变化还会导致历史列表消失。

---

## 二、同类产品全景调研

我们将现有生态中的同类工具分为三大阵营：**商业/多端通用平台**、**Antigravity 社区开源工具**、以及 **其他 AI 编程助手（Cursor / Claude Code / Cline）生态工具**。

### 2.1 商业 / 多 Agent 通用平台

| 产品名称 | 支持平台 | 核心机制 | 优点 | 局限性 |
| :--- | :--- | :--- | :--- | :--- |
| **SpecStory** | Cursor, VS Code Copilot, Claude Code, Codex, Gemini CLI | IDE 插件 + CLI 包装器，将对话实时转为项目内 `.specstory/history/*.md`，支持 SpecStory Cloud | 1. 极佳的 Git 友好度（纯 Markdown）<br>2. 内置敏感密钥自动脱敏（Redaction）<br>3. 支持云端跨机搜索与分享 | 1. **未原生深度适配 Antigravity** 的 `brain/` 产物与 `.db` 状态<br>2. 偏向“可读归档”，无法还原 IDE 原生运行态<br>3. 云端同步依赖厂商托管服务 |
| **ChatSync** | Cursor, Antigravity, Copilot, Claude Code | VS Code 插件，抓取不同工具的本地历史汇总到统一缓存 | 1. 跨 IDE 聚合视图<br>2. 安装门槛低 | 1. 偏重聚合查看，缺乏 3-2-1 容灾加密备份<br>2. 无坏盘离线提取向导 |
| **OwnYourChat** | Claude Web 及多平台 | 本地优先（Local-First）同步至统一 SQLite + 内置 MCP Server | 1. 数据完全自主掌控<br>2. 通过 MCP 让 AI 检索历史对话 | 1. 缺乏针对 Antigravity 二进制/Artifacts 的完整快照与原生还原能力 |

### 2.2 Antigravity 社区开源工具

社区针对 Antigravity 升级或索引损坏已涌现一批脚本工具，但普遍偏“事后急救”：

| 项目名称 | 形态 | 核心功能 | 优点 | 局限性 |
| :--- | :--- | :--- | :--- | :--- |
| **`antigravity-history`** (`neo1027144-creator`) | CLI + VS Code 扩展 | 提取、恢复并分析本地 Antigravity 对话，支持思维链、工具输出与 Markdown/JSON 导出 | 对 Antigravity 数据格式解析较深，保真度高 | 偏重单机提取与导出，缺乏自动增量云备、端到端加密和灾备管理 |
| **`Antigravity_Conversation_Restorer`** | 跨平台脚本工具 | 自动处理数据库修复、`.db-wal` Checkpoint 一致性检查与定时时间戳备份 | 关注到了 SQLite WAL 一致性问题 | 缺少可视化 UI、去重压缩、异地多端同步（S3/WebDAV/Git）和离线阅读器 |
| **`antigravity-auto-sync`** | 同步脚本套件 | 跨平台/云端自动同步 Antigravity 数据 | 解决了基础跨设备同步需求 | 缺乏敏感信息脱敏、细粒度按项目/会话恢复及脱离 IDE 的工程文档提取 |
| **`antigravity-conversation-recovery`** / `antigravity-history-fixer` | 修复脚本 | 扫描本地目录、从产物重建标题与侧边栏索引 | 升级丢记录时的救急利器 | 纯事后修复工具，无法防范硬盘物理损坏 |
| **`antigravity-move-chat-to-projects`** | CLI 工具 | 打包单个/多个会话为便携 `.zip` 并迁移到新电脑 | 轻量便携，适合点对点迁移 | 手动触发，无后台守护与持续容灾 |

### 2.3 其他 AI 编程助手生态（Cursor / Claude Code / Cline）

| 项目名称 | 目标工具 | 值得借鉴的设计亮点 |
| :--- | :--- | :--- |
| **`cursaves`** (`Callum-Ward`) | Cursor | 使用私有 Git 仓库同步，并内置**跨设备工作区路径重写（Path Rewriting）**机制，解决换电脑后路径不一致导致会话“消失”的问题。 |
| **`cursor-history`** | Cursor | 支持全文检索、按项目过滤、导出 Markdown/JSON 甚至微调数据集。 |
| **`claude-conversation-transfer`** | Claude Code | Go 单二进制免依赖，支持整项目打包与单会话粒度合并（`export-session`/`import-session`），自动处理 macOS ↔ Windows 路径转换。 |
| **`claude-code-sync`** | Claude Code | 基于 JSONL 增量特性自动镜像到私有 Git 仓库，版本历史天然可追溯。 |

---

## 三、核心能力横向对比矩阵

| 评估维度 | SpecStory | Antigravity 社区脚本群 | Cursor/Claude 迁移工具 | **Hajimi ChatBackup（本项目定位）** |
| :--- | :---: | :---: | :---: | :---: |
| **多端 AI Agent 统一适配**（Antigravity / Codex / Claude / VS Code / Trae / WorkBuddy） | ⚠️ 部分支持（缺 Antigravity/Trae/WorkBuddy） | ❌ 仅 Antigravity | ❌ 仅单一工具 | **✅ 全主流工具原生适配 + 自定义插件扩展** |
| **SQLite WAL 热备份防损坏**（`.db` / `state.vscdb`） | N/A | ⚠️ 部分支持 | ⚠️ 部分支持 | **✅ SQLite Online Backup API 原子快照** |
| **离线容灾与跨工具统一工程提取**（坏盘免装 IDE 直接搜/读） | ✅ | ⚠️ 仅脚本导出 | ⚠️ 仅 CLI | **✅ 统一 USIR 格式 + 内置离线阅读器 + 导出 MD/HTML/ZIP** |
| **多目标 3-2-1 备份**（本地/USB/Git/WebDAV/S3） | ⚠️ 仅本地+官方云 | ❌ 多为单一目标 | ⚠️ 仅本地/Git | **✅ 多目标并行策略（本地盘 + 云端/NAS/Git）** |
| **端到端加密（E2EE）+ 敏感密钥脱敏** | ⚠️ 仅脱敏，非零知识加密 | ❌ | ❌ | **✅ AES-256-GCM 零知识加密 + 本地脱敏引擎** |
| **增量去重压缩**（节省数 GB 空间） | ❌ | ❌ | ❌ | **✅ 内容寻址（SHA-256）去重 + Zstd 高效压缩** |
| **跨机原生还原 + 工作区路径重写** | ❌ | ⚠️ 仅部分工具 | ✅ | **✅ 按工具选择性还原 + 自动路径映射重写** |
| **桌面常驻静默守护（GUI + 系统托盘）** | ✅（IDE内） | ❌（多为 CLI） | ❌（CLI） | **✅ 轻量 Tauri 桌面端（脱离任意 IDE 独立运行）** |

---

## 四、调研结论与产品差异化定位

### 4.1 关键洞察
1. **必须独立于所有 IDE 运行**：开发者同时使用多款 IDE 与终端 Agent，只有作为**独立的轻量级桌面守护进程**，才能在任意工具崩溃、关闭甚至跨工具切换时统一执行容灾。
2. **适配器插件化 + 统一中间表示（USIR）**：
   - **原始还原轨（Raw Fidelity）**：按各工具原始目录与数据库结构无损快照，用于新机一键恢复各工具原貌。
   - **统一工程提取轨（Unified Human-Readable）**：通过各工具的 `AgentAdapter` 将异构格式（SQLite / JSONL / `state.vscdb` / Blobs）统一解析为标准中间模型（USIR），实现**跨 Antigravity / Codex / Claude / VS Code / Trae / WorkBuddy 的全局全文检索与离线工程文档提取**。
3. **安全与隐私是开发者的底线**：先本地脱敏（可选）、再端到端零知识加密、最后同步至用户自选存储（S3/R2/WebDAV/NAS/私有 Git/移动硬盘）。

### 4.2 产品定位
> **Hajimi ChatBackup（AI Dev Vault）** 是一款**本地优先、零知识加密、面向全栈 AI 编程工具（Antigravity / Codex / Claude / VS Code / Trae / WorkBuddy 及可扩展插件）的 3-2-1 容灾级会话备份与统一离线工程提取桌面应用**。
> 平时在系统托盘静默增量守护所有 AI 工具；当电脑无法启动或硬盘损坏时，凭借任意一台新电脑和恢复密钥，3 分钟内即可跨工具全文检索并提取全部历史工程文档，或按需无损还原各 IDE 开发上下文。
