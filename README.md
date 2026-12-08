# Personal Life Hub · 个人生活管理

本地优先的个人任务、项目、学习与时间管理桌面应用。所有数据保存在本机 SQLite 数据库中，无需注册账号，也不依赖云端服务。

## 主要功能

- **日程与任务**：Inbox 快速收集、时间块安排、截止日期，以及六种状态视图（Inbox 未安排、待办、进行中、部分完成、已完成、已取消）。
- **重复任务**：按天 / 周 / 月等规则自动生成下一次出现，避免手动重复录入。
- **项目管理与阶段**：项目下维护阶段，任务可关联项目与阶段，跟踪整体进度与投入。
- **学习档案**：学习方向、阶段目标与里程碑，记录学习主题及关联任务的投入。
- **全局计时**：Focus / Pause 计时，同一时间仅一个运行中的计时，片段可归属到任务或学习主题。
- **提醒与系统托盘**：为任务设置提醒，由后台调度在到点后发送 Windows 通知，关闭主窗口后仍可继续调度。
- **时间统计**：按日 / 周 / 月查看投入趋势与分类占比，图表基于 ECharts 渲染。
- **本地快速输入**：用自然语言式的短句快速创建任务，解析规则完全在本地离线执行。

## 技术栈

| 层次 | 技术 |
| --- | --- |
| 桌面框架 | Tauri 2 |
| 前端 | Vue 3 + TypeScript + Vite + Pinia + Vue Router |
| 样式与组件 | Tailwind CSS 4 + shadcn-vue / Reka UI |
| 后端 | Rust |
| 存储 | SQLite（sqlx，开启 WAL） |

### 项目结构

```
.
├── src/                  # Vue 3 前端：views 页面、components 组件、stores 状态、services 调用封装
├── src-tauri/            # Rust 后端
│   ├── src/              # 命令注册、数据库访问层、快速输入解析、提醒调度、托盘
│   ├── migrations/       # SQLite 迁移脚本
│   └── tauri.conf.json   # 应用标识、窗口、构建与 CSP 配置
├── index.html
└── package.json
```

前端通过 Tauri IPC 调用 Rust 命令，数据库读写与业务校验全部在 Rust 侧完成；业务数据只存放在 SQLite 中，前端不直接访问数据库文件。

## 本地开发

前置依赖：

- Node.js（含 npm）
- Rust 工具链（stable）
- Windows 上需安装 WebView2 运行时（Windows 10/11 通常已预装）

常用命令：

```bash
npm install          # 安装前端依赖
npm run tauri dev    # 启动开发模式（前端热更新 + Rust 后端）
npm run build        # 仅构建前端产物
npm run tauri build  # 构建 Windows 安装包（NSIS / MSI）
```

安装包产物位于 `src-tauri/target/release/bundle/`。

## 数据位置与备份

Windows 下数据库文件位于：

```
%LOCALAPPDATA%\com.personallifehub.desktop\data\personal_life_hub.db
```

- 应用标识为 `com.personallifehub.desktop`。
- 数据库使用 WAL 模式，备份时请同时保留同目录下的 `-wal` 与 `-shm` 文件，或在应用退出后整份复制数据库文件。
- 建议定期将整个 `data` 目录复制到其他磁盘保存。

## 版本与状态

当前版本：`v1.0.0`，核心流程已完成开发与验收。

已知边界：

- 仅支持 Windows。
- 未接入 AI 能力与云同步，数据不跨设备共享。
- 通知横幅依赖 Windows 系统通知与应用通知权限，勿扰模式下可能只进入通知中心而不弹出横幅。
