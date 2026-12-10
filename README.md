# agyline

**简体中文** | [English](README.en.md)

为 [Antigravity CLI](https://antigravity.google/docs/cli/statusline)（`agy`）打造的原生 Rust 状态栏，采用 Cometix 风格，快速且零外部依赖。

![agyline v2.0.11 状态栏预览](assets/preview-v2.0.11.png)

由 v2.0.11 的内置 `--preview` 样例渲染，展示宽、中、窄三种终端布局。

## 一键安装

首次安装请运行对应平台的命令，然后重启 `agy`。**Windows 升级前请先关闭所有 `agy` 会话**，再运行同一条命令。Windows PowerShell 5.1 需要启用 TLS 1.2 才能下载脚本。

**Windows PowerShell (x64)**

```powershell
& ([scriptblock]::Create((New-Object Net.WebClient).DownloadString('https://github.com/TakiGuan/agyline/releases/latest/download/install.ps1')))
```

**macOS (Intel / Apple Silicon) · Linux (x64, glibc)**

```sh
(script=$(curl -fsSL https://github.com/TakiGuan/agyline/releases/latest/download/install.sh) && sh -c "$script")
```

脚本校验同一 Release 的 SHA256，安装到 `~/.antigravity`，并配置状态栏和标题。可用 `AGYLINE_INSTALL_DIR` 指定安装目录。Windows 遇到带空格的路径会尝试使用系统短路径；系统未提供短路径时通过 PowerShell 调用程序。

修改已有 `settings.json` 前会在同目录生成逐字节备份。配置相同时跳过写入，已有其他命令时提示如何显式替换。安装输出包含可复制的恢复命令，只撤销这次接入涉及的字段，保留后来添加的设置。首次创建配置时，恢复会移除新增字段并保留 JSON 文件。

## 功能

- **零外部 crate，仅使用 `std`**：可离线编译为单个原生可执行文件，内置 JSON 和 TOML 解析器，无脚本运行时开销。
- **Cometix 风格布局**：
  - **左侧**：当前模型及推理强度，支持 Gemini、Claude、OpenAI/Codex、DeepSeek、Copilot 的专属 Nerd Font 图标，以及 Vim 模式、工具确认提示、工作目录、Git 分支与状态、领先或落后提交数、上下文用量和提示词缓存命中率。
  - **右侧**：`cycle_mode`（`plan` / `auto` / `accept-edits`）及文档、闪电、方框编辑图标，实时活动（运行中的子代理、后台任务、产物数量），按模型区分的 `5H` / `7D` 滚动配额用量与重置倒计时，以及预估会话费用。
- **非阻塞 Git SWR 缓存**：渲染时直接读取 `.git/HEAD`，独立后台进程异步刷新 `git status`。Windows 使用 `CreateProcessW` 并设置 `bInheritHandles = FALSE`，避免继承管道句柄导致挂起。
- **四阶段响应式布局**：优先精简右侧信息，再精简左侧信息，窄终端下可换行显示。
- **感知会话状态的终端标题**：`--title` 为 agy 原生 `title.command` 输出纯文本标题。Windows 后台监视进程每 250 毫秒更新工作动画，每秒切换待操作提示，完成标记在五秒后消失。也兼容原有的 Windows 控制台标题直接同步方式。
- **Windows 原生终端铃声通知**：工作返回空闲、进入工具确认、进入错误状态时，各通过会话控制台发送一次 BEL 通知。重复回调和动画帧不会重复通知。
- **Windows 孤儿进程回收与退出监视**：单个全局后台进程统一等待 `agy.exe` 退出、标题更新和动画时限。任一 agy 会话退出时，自动回收 CPU 时间为 `0ms` 且处于 `Suspended` 状态的孤儿副本，包括热替换留下的 `.old.*` 备份。最后一个 agy 退出后，监视进程也会退出。进程扫描和定期回收采用各自较低频率的调度。

## 环境要求

- 从源码构建时需要 Rust 1.89+ 工具链（`cargo` / `rustc`，edition 2021）。
- 安装 [Nerd Font](https://www.nerdfonts.com/)，建议使用 v3.5+，以支持原生 `nf-cod-claude` 和 `nf-cod-openai` 字形。也可使用 `--classic` 切换到普通 Unicode 符号。

## 下载预编译版本

[GitHub Releases](https://github.com/TakiGuan/agyline/releases) 提供 Windows（`x86_64`）、Linux（`x86_64`）和 macOS（`arm64` / `x86_64`）的预编译文件，以及 `SHA256SUMS.txt` 校验文件。

## 从源码构建

```bash
git clone https://github.com/TakiGuan/agyline.git
cd agyline
cargo build --release
```

将编译产物复制到固定位置，例如 `~/.antigravity/agyline.exe`。Windows 产物为 `target/release/agyline.exe`，macOS/Linux 为 `target/release/agyline`。

## Antigravity CLI 配置

在 `~/.gemini/antigravity-cli/settings.json` 中添加 `statusLine` 和 `title`：

```json
{
  "statusLine": {
    "type": "command",
    "command": "C:\\Users\\<you>\\.antigravity\\agyline.exe --no-title"
  },
  "title": {
    "type": "command",
    "command": "C:\\Users\\<you>\\.antigravity\\agyline.exe --title"
  }
}
```

原生[标题命令](https://antigravity.google/docs/cli/title)接收与状态栏相同的 JSON。`--no-title` 关闭状态栏对 Windows 标题的直接写入。标题命令向 agy 提供当前动画帧，Windows 后台监视进程在回调间隙继续更新后续帧。Linux 和 macOS 用户请将两处命令替换为实际安装的可执行文件路径。

Windows 下请使用不含空格的安装路径，且不要在上述命令字符串内给可执行文件路径额外加引号。在 agy 1.5.18 中，内嵌引号可能以转义后的字面字符传入 `cmd.exe`，导致“无法识别命令”错误。JSON 中的双反斜杠仍需保留。

标题优先使用会话名称。没有会话名称时，显示带 Unicode 图标的目录标题，包含父目录、当前目录，以及可用的 Git 分支。可通过配置文件中的 `[title.icons]`、`[title.aliases]` 和 `[title.branches]` 自定义目录图标与别名。没有工作目录时，回退为 `Antigravity`。状态图标直接放在名称前，不附加文字标签或分隔符：

| 状态 | 前缀 |
| :--- | :--- |
| 等待工具确认，优先于其他状态 | `[ ! ]` ↔ `[ · ]` |
| 工作中、使用工具或审查中 | `[ ◐ ]` → `[ ◓ ]` → `[ ◑ ]` → `[ ◒ ]` |
| 初始化或认证中 | `[ ◐ ]` → `[ ◓ ]` → `[ ◑ ]` → `[ ◒ ]` |
| 空闲，但仍有运行中的后台任务或子代理 | `[ ◐ ]` → `[ ◓ ]` → `[ ◑ ]` → `[ ◒ ]` |
| 工作或确认结束后转为空闲，且无后台工作 | 显示 `[ ✓ ]` 五秒，随后移除前缀 |
| 初始空闲，或错误后的空闲 | 无前缀 |
| 错误 | `[ × ]`，下次状态变化时清除 |
| 缺失或未知状态 | 无前缀 |

例如，`[ ◐ ] Fix authentication` 会依次切换为 `[ ◓ ]`、`[ ◑ ]` 和 `[ ◒ ]`。工作结束时显示 `[ ✓ ] Fix authentication`，五秒后变为 `Fix authentication`。重复的空闲回调不会延长完成标记的显示时间。新会话会重新初始化状态。完成标记仅表示 agy 已返回空闲，包括取消后的空闲，不代表任务或测试成功。

工作动画每 250 毫秒推进一帧，每秒旋转一周。工具确认提示每 1,000 毫秒切换一次。现有 Windows 监视进程在等待循环中处理动画，无需额外常驻进程或动画线程。回调通过用户临时目录中的小型状态文件传递信息，文件按 agy 进程 ID 和创建时间区分。监视进程在连接控制台前核对进程身份，并清理过期的会话文件。使用会话名称时跳过 Git 查询，目录标题回退会读取仓库和分支信息。

工作返回空闲、首次等待工具确认或会话进入错误状态时，监视进程还会发送一次 BEL（`U+0007`）。通知直接写入对应控制台，不会混入捕获的状态栏或标题输出。初始空闲和重复回调不会触发铃声。为避免监视进程重启后重复通知，待发送通知会在投递前标记为已消费，超过五秒的通知会被丢弃。因此，进程中断或控制台不可用时，通知可能丢失。

Windows Terminal 通过自身设置（包括 `bellStyle`）控制铃声指示、声音或闪烁。agyline 不修改这些设置，也不跟踪标签页焦点。`[ ✓ ]` 完成标记仍保持五秒显示时间，与终端铃声指示相互独立。

标题会经过净化处理，总长度限制为 60 个显示列，包括状态前缀，且不包含 ANSI 样式。默认标题图标使用 Unicode 符号，无需 Nerd Font 字形，实际外观取决于终端标题字体。

Linux、macOS、使用 `--no-watch`，或不在 agy 进程树内运行时，只显示静态首帧，空闲时不带状态前缀，也不跟踪完成状态或发送铃声通知。未配置 `title.command` 的原有 Windows 配置仍可通过直接标题同步获得相同的动画和通知，除非设置了 `--no-title` 或 `title = false`。替换正在运行的安装版本后，需要重启其监视进程，或关闭所有 agy 会话后重新打开，以加载新版监视代码。

## 配置文件（可选）

`agyline` 无需配置即可使用。如需自定义监视间隔、Git 缓存有效期或显示内容，可在可执行文件旁生成 TOML 配置，避免在命令行中堆叠参数：

```bash
agyline --init-config
```

启动时，`agyline` 优先查找可执行文件旁的 `<exe_stem>.toml`，例如将程序重命名为 `statusline.exe` 后对应 `statusline.toml`，其次查找 `agyline.toml`。优先级为 **命令行参数 > TOML 配置 > 内置默认值**。

```toml
glyphs = "nerd"          # "nerd" | "classic"
title = true             # Direct Windows title sync, disable when using title.command

[layout]
width = "auto"           # "auto" or integer column count
dir_style = "name"       # "name" | "parent" | "tilde"
quota_mode = "used"      # "used" | "remaining"

[git]
fast = false             # true = read .git/HEAD only (skip git status)
cache_ms = 5000          # SWR fresh cache TTL in ms
timeout_ms = 10000       # Background git status timeout in ms

[watcher]
enabled = true           # Windows single-instance agy.exe exit watcher
poll_ms = 30000          # Rescan interval for newly opened agy.exe (1000..300000)
exit_settle_ms = 500     # Wait after agy exit before reaping (100..5000)
reap_interval_secs = 60  # Periodic orphan reap interval (10..3600)
reap_min_age_secs = 15   # Min age for periodic orphan reap (1..3600)

[segments]
model = true
dir = true
git = true
context = true
cache = true
mode = true
vim = true
subagents = true
tasks = true
artifacts = true
quota = true
cost = true
```

## 命令行参数

| 参数 | 说明 |
| :--- | :--- |
| `--classic`, `--no-nerdfont` | 使用普通 Unicode 符号替代 Nerd Font 字形 |
| `--dir-style name\|parent\|tilde` | 目录显示方式，默认为 `name` |
| `--quota-mode used\|remaining` | 显示已用配额百分比（默认）或剩余配额百分比 |
| `--fast-git` | 仅读取 `.git/HEAD`，跳过后台 `git status` |
| `--title` | 从标准输入 JSON 生成感知状态的纯文本标题，供 agy 的 `title.command` 使用 |
| `--no-title` | 渲染状态栏时不直接同步 Windows 标题 |
| `--no-watch` | 禁用 Windows 单实例 `agy.exe` 退出监视进程 |
| `--no-model`, `--no-dir`, `--no-git`, `--no-context`, `--no-cache` | 隐藏对应的左侧信息段 |
| `--no-mode`, `--no-activity`, `--no-quota`, `--no-cost` | 隐藏对应的右侧信息段 |
| `--no-vim` | 隐藏 CLI 传入的 Vim 模式前缀，例如 NORMAL 模式的 `[N]` |
| `--configure [--replace]` | 配置状态栏和标题。替换现有命令需显式指定 `--replace`，修改前自动备份 |
| `--restore <backup\|--new>` | 从备份恢复本次修改的字段。首次创建配置时使用 `--new` 移除新增字段 |
| `--init-config` | 在可执行文件旁创建带注释的默认 `.toml` 配置 |
| `--preview [--width N]` | 使用样例数据展示宽、中、窄三种布局 |
| `--legend` | 输出各信息段图例和可用参数 |
| `--version` | 输出版本信息 |

设置 `NO_COLOR=1` 可禁用 ANSI 颜色输出。

## 致谢

- 视觉设计参考 [Haleclipse/CCometixLine](https://github.com/Haleclipse/CCometixLine)。
- Antigravity CLI 数据格式参考 [weby-homelab/antigravity-cli-statusline](https://github.com/weby-homelab/antigravity-cli-statusline) 和 Antigravity CLI 官方文档。
- 感谢 [LINUX DO](https://linux.do) 社区的讨论与分享。

## 许可证

[MIT](LICENSE)
