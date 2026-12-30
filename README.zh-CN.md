# ViaAnything

> **Via Integrated · 原生测试分支**（macOS 14+，仅 Apple Silicon）
> 请使用[独立构建、使用及回滚说明](native/README.md)。原版安装器不安装本测试包。
> 仅供测试，真机流量、内存和长测仍需验证。下方发布信息适用于原版。

[![macOS CI](https://github.com/Serenbuild/ViaAnything/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Serenbuild/ViaAnything/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Serenbuild/ViaAnything?include_prereleases&style=flat&label=release)](https://github.com/Serenbuild/ViaAnything/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-green?style=flat)](LICENSE)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-30383c?style=flat&logo=apple&logoColor=white)
![Apple Silicon | Intel](https://img.shields.io/badge/arch-Apple_Silicon_%7C_Intel-456a76?style=flat)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat&logo=tauri&logoColor=white)
![React 19](https://img.shields.io/badge/React-19-087ea4?style=flat&logo=react&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-327b94?style=flat&logo=rust&logoColor=white)

**一个启动台，按你指定的代理启动桌面应用。**

[English](README.md) · **简体中文** · [下载与版本](https://github.com/Serenbuild/ViaAnything/releases) · [反馈问题](https://github.com/Serenbuild/ViaAnything/issues) · [MIT License](LICENSE)

ViaAnything 是一款**轻量、隐私优先的跨平台桌面代理启动器**：为不同 APP 设置自己的 HTTP / SOCKS5 本地代理，按需启动应用，**不修改系统全局代理**。界面采用 React、TypeScript、Tailwind 与 shadcn/ui 设计规范，使用简洁的玫瑰粉色系，支持中文 / English 即时切换。

<p align="center">
  <img src="docs/images/home-zh-CN.png" width="900" alt="ViaAnything 应用启动页，展示三个示例应用及其代理配置">
  <br>
  <sub>首页截图 · 示意数据</sub>
</p>

> **发行状态：** v0.1.4 提供 macOS Apple Silicon 和 Intel 两种原生架构的 DMG。**两套都未经 Apple 签名与公证，属于开发者 Pre-release，非正式稳定版。** Intel 版本尚未在 Intel 真机上测试。ViaAnything 原名 LaunchAnything。

## 下载与安装
> **Mac 下载入口（未签名 Pre-release）：** [Apple Silicon arm64 DMG](https://github.com/Serenbuild/ViaAnything/releases/download/v0.1.4/ViaAnything_v0.1.4_macos_arm64_UNSIGNED.dmg) · [Intel x86_64 DMG](https://github.com/Serenbuild/ViaAnything/releases/download/v0.1.4/ViaAnything_v0.1.4_macos_x86_64_UNSIGNED.dmg) · [下载与 SHA-256 校验](https://github.com/Serenbuild/ViaAnything/releases/tag/v0.1.4)。按芯片选择，均无需本地编译。**需要 macOS 14 或更高版本；macOS 12 和 13 请使用 [v0.1.3](https://github.com/Serenbuild/ViaAnything/releases/tag/v0.1.3)。**首次启动仅在确认下载可信且属于未识别开发者拦截时，对该应用执行“仍要打开”。

### Mac 快捷安装：复制一条命令

**macOS Apple Silicon（M 系列）现在可以不预装 Git、Homebrew、Node.js 或 Rust，直接通过官方脚本从源码安装。**

```bash
INSTALLER="$(mktemp "${TMPDIR:-/tmp}/viaanything-installer.XXXXXXXX")" && curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/Serenbuild/ViaAnything/main/scripts/install-macos.sh -o "$INSTALLER" && bash "$INSTALLER" --install --yes
```

安装器会检查 macOS 和芯片架构，在用户授权下安装缺少的 Node.js 22（校验官方 SHA-256）和 Rust，从本仓库锁定某次 Git 提交的源码编译 APP，并复制到 **`~/Applications/ViaAnything.app`**，完成后自动打开。**这是本机编译安装，并非已经签名公证的 DMG。** 初次编译可能需要 10–30 分钟以上、数 GB 空间，具体取决于机器与网络。

如果缺少 **Xcode Command Line Tools**，macOS 会显示需要用户亲自确认的系统安装对话框。**完成安装后，重新运行同一条命令即可继续**；不会重复安装已有工具，也不会要求关闭 Gatekeeper、执行 sudo 或修改系统代理。

运行远程脚本前，建议[先查看源码](scripts/install-macos.sh)。`--yes` 表示授权安装用户目录内的依赖。给 Codex / Claude Code 等 Agent 使用时，建议先运行 `bash "$INSTALLER" --check --json` 和 `--plan`，再执行 `--install --yes --no-launch`；遇到退出码 `20` 就等待用户完成系统对话框并重试。详见 **[Agent 完整安装操作手册](docs/AGENT_INSTALL.md)**。

> Intel Mac 可直接下载原生 x86_64 DMG；Windows 版本尚未发布，**不能**使用此 macOS 安装脚本。经 Apple 签名与公证的正式稳定版仍需等待。

## 功能

- **应用启动台**：集中管理应用与其代理配置。支持 macOS `.app`。
- **独立代理配置**：HTTP / SOCKS5、地址、端口、绕过主机（`NO_PROXY` 等）。
- **三种代理启动模式**：环境变量、Chromium / Electron 启动参数、组合模式。
- **原生启动**：Rust 后端校验参数，macOS 使用 Swift/AppKit LaunchServices。
- **安全边界**：端口 TCP 不可达时拒绝启动，隔离父进程遗留的代理环境，避免已运行 APP 悄悄复用旧进程。
- **本地优先**：配置以版本化 JSON 保存在本机；不要求登录账号，不收集遥测。配置文件损坏时会说明原因，并可先备份再重置。
- **双语与效率**：简体中文 / 英文即时切换，记住语言偏好；报错用当前语言说明原因和解决办法；macOS 支持 `⌘ K` 搜索与 `⌘ N` 新增应用。

## 日常使用

1. 先运行 Shadowrocket、Clash、v2rayN、Xray 等代理客户端，确认它在本机监听 HTTP 或 SOCKS5 端口。
2. 在 ViaAnything 的「代理配置」中新增代理，填写**真实的协议、主机、端口**，测试 TCP 连接。
3. 添加目标应用，为其绑定代理并选择启动模式。**请先完全退出目标 APP 及其后台进程**，再从启动台打开。
4. 使用目标应用自身的连接日志、实际请求或出口 IP 验证代理效果。

| 启动模式 | 方式 | 更适合 |
|---|---|---|
| 环境变量 | `HTTP_PROXY`、`HTTPS_PROXY`、`ALL_PROXY` 等 | 遵循代理环境变量的程序和子进程 |
| Chromium 参数 | `--proxy-server`、`--proxy-bypass-list` | 接受启动参数的 Chromium / Electron 程序 |
| 组合模式 | 同时提供两种配置 | 多网络栈程序的兼容性测试，**不是强制全流量代理** |

**SOCKS5 提示：** 部分客户端支持 `socks5h://`（代理侧 DNS），而 Chromium 接受 `socks5://`。个别 Electron 组件对 `socks5h://` 不兼容；可以为此类 APP 配置经过验证的本地 HTTP / mixed 代理监听。详见 [Antigravity 代理兼容性记录](docs/antigravity-proxy.md)。

**重要限制：** 端口 TCP 连通、进程成功启动，都**不能证明应用全部网络流量经过代理**。ViaAnything 不是 VPN、网络过滤器或强制透明代理，也不会安装网络扩展或修改全局代理。

## 开发者：从源码运行

以下内容仅面向贡献者或需要自定义开发的用户；普通用户不需要安装开发工具。

### macOS Apple Silicon

要求 macOS 14+、Node.js 22+、Rust stable、Xcode Command Line Tools。仅在尚未安装时执行：

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

git clone https://github.com/Serenbuild/ViaAnything.git
cd viaanything
npm ci
npm run doctor
npm run dev
```

`npm run dev` 会弹出独立 **ViaAnything 桌面窗口**。浏览器打开的 `http://127.0.0.1:1420` 只是 Vite 预览，**无法访问 Tauri 原生配置和启动 API**。

本地构建未签名 `.app` / `.dmg`：

```bash
npm run build
```

### macOS Intel

在 Intel Mac 上，安装同样的开发工具后：

```bash
npm ci
rustup target add x86_64-apple-darwin
npm run build:macos-intel
npm run verify:macos-intel
```

更多说明：[Intel 构建指南](docs/INTEL_PREVIEW.md)。

### 测试与架构

```bash
npm run doctor
npm run test:doctor
npm run test:release-contract
npm run typecheck
npm test
npm run test:rust
npm run lint:rust
npm run prepare:macos
npm run test:macos-launch
npm run build
```

技术栈：**Tauri 2.12 / Rust + Swift/AppKit（macOS） + React 19 / TypeScript / Tailwind / Radix（shadcn 风格）**。开发遵循 **SDD + TDD**：规格与验收标准 → 自动化测试 → 实现与重构 → CI → 真机验收。

相关文档：[架构与安全](docs/architecture.md) · [测试计划](docs/test-plan.md) · [工程约定](AGENTS.md) · [配色设计](docs/design/color-tokens.md) · [Release / 签名计划](docs/RELEASING.md)。

## 发布与分支策略

- `main`：Apple Silicon 与 Intel 原生构建及共同 UI。
- **Release**：从 `main` 手动生成 Draft Release，先审核安装包、校验和、签名与公证状态。当前只发布未签名 Pre-release，尚无 Stable Release。

**隐私与安全：** 不要把访问令牌、Cookie、邮箱、认证密钥或完整敏感日志上传到 Issues。macOS helper 需要非 App Sandbox 环境传入新进程启动变量。当前版本不支持凭据管理、云同步或强制代理劫持。

[MIT License](LICENSE) · [提交问题或建议](https://github.com/Serenbuild/ViaAnything/issues)

## 集成版实验分支 · M0

在 macOS 14+ Apple Silicon 上运行 `bash native/m0/build.sh`，再运行
`native/m0/build/Prototype`。选择来源后可预览两类绑定的下一步检查。
原型不连接端点、不启动应用或内核。仅在勾选「记住选择」时保存来源，取消勾选即可清除。
关闭窗口即退出。参见[基线实验步骤](tools/m0/README.md)。旧版启动器、安装器与配置保持原样。
