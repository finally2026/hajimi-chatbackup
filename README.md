# Hajimi Vault (`hajimi-chatbackup`)

> **全栈 AI 开发会话 3-2-1 容灾备份、离线工程提取与 Token/费用分析桌面平台**  
> Built with **Tauri v2 + Rust + React 19 + TypeScript** · **Claude Editorial Light/Dark Theme**

## 核心特性

1. **12 类主流 AI 开发工具自动发现与原生适配**
   - **Antigravity** (`~/.gemini/antigravity/`)：SQLite WAL + Brain Artifacts + `annotations/*.pbtxt`
   - **Cursor** (`%APPDATA%\Cursor\User\`)：`state.vscdb` (`cursorDiskKV` Composer & Bubbles)
   - **OpenCode** (`~/.local/share/opencode/opencode.db`)：关系型 SQLite
   - **Claude Code** (`~/.claude/`)、**OpenAI Codex** (`~/.codex/`)、**MiniCode** (`~/.mini-code/`)
   - **VS Code** (Copilot / Cline / Roo Code)、**Trae IDE** (`state.vscdb`)
   - **WorkBuddy** (`~/.workbuddy/`)、**CodeBuddy** (`~/.codebuddy/`)
   - **DeepSeek Harness** (`.jsonl.zstd`)、**通用 Agent Harness** (`.harness/`)
2. **自定义目录热备份 & 后台守护进程**
   - 支持添加任意本机目录，自动嗅探 SQLite 文件走 **SQLite Online Backup API**（WAL 安全无锁热拷贝），普通文件免锁共享读。
   - 内置 `notify` 文件监听防抖热备 + Tokio 定时同步调度（每 30 分钟 / 每小时 / 每日定点 / 自定义 Cron）。
3. **零知识加密、去重压缩与多端 3-2-1 同步**
   - **SHA-256 内容寻址去重 + Zstd 压缩**，支持 **Argon2id + AES-256-GCM** 端到端加密与 192-bit 恢复密钥生成。
   - 支持同步至 **本地外置移动硬盘 / WebDAV (群晖 NAS / Nextcloud / 坚果云) / S3 & Cloudflare R2**（AWS SigV4）。
   - 支持全量 **SHA-256 完整性校验**。
4. **坏盘 / 新机灾备恢复与离线提取**
   - **模式 A（离线工程提取）**：无需安装任何原 IDE，直接解包为可读目录 + 独立离线 `index.html` 索引，支持导出自动脱敏的 Markdown（屏蔽 OpenAI/Anthropic/Google/GitHub API Key 与私钥）。
   - **模式 B（原生还原 + 路径重写）**：支持跨机工作区路径前缀自动重写（如 `D:\old\` → `E:\new\`）。
5. **Token、开发时间段与费用评估统计**
   - 5 指标开发成就概览（累计 Token、单日峰值、最长任务用时、最长/当前连续天数）。
   - 42 周 **Token 活动点阵热力图**（每天 / 每周 / 累计）、**24 小时开发时段作息分布**、**多维度用量历史**（按功能/模型/工具）、**可展开 Top 5 会话排行**。
   - 支持 **USD / CNY 双币种**、**自定义模型单价表**、**Prompt 缓存节省**、**订阅 ROI 对比** 与 **CSV 报表导出**。

## 文档与原型

- 竞品调研报告：[docs/01-competitive-research.md](docs/01-competitive-research.md)
- 产品需求与技术开发文档：[docs/02-design-and-architecture.md](docs/02-design-and-architecture.md)
- 独立交互式 HTML 原型：[prototype/index.html](prototype/index.html)

## 本地开发与构建

### 环境要求
- Node.js 20+
- Rust 1.77+ & Cargo
- Windows WebView2 / macOS Xcode CLT / Linux WebKitGTK

### 运行命令
```bash
# 安装前端依赖
npm install

# 启动 Tauri 桌面端开发模式
npm run tauri dev

# 运行 Rust 单元测试（涵盖 AES-GCM 加解密、敏感信息脱敏、SQLite WAL 热备份）
cargo test --manifest-path src-tauri/Cargo.toml

# 打包发布桌面安装包
npm run tauri build
```
