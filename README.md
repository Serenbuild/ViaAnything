# ViaAnything

> **Via Integrated · native test branch** for macOS 14+ on Apple Silicon only.
> See [build, usage and rollback](native/README.md). The existing installer
> targets the original release described below. Device traffic, memory and
> endurance results are pending.

[![macOS CI](https://github.com/Serenbuild/ViaAnything/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Serenbuild/ViaAnything/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Serenbuild/ViaAnything?include_prereleases&style=flat&label=release)](https://github.com/Serenbuild/ViaAnything/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-green?style=flat)](LICENSE)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-30383c?style=flat&logo=apple&logoColor=white)
![Apple Silicon | Intel](https://img.shields.io/badge/arch-Apple_Silicon_%7C_Intel-456a76?style=flat)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat&logo=tauri&logoColor=white)
![React 19](https://img.shields.io/badge/React-19-087ea4?style=flat&logo=react&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-stable-327b94?style=flat&logo=rust&logoColor=white)

**One launchpad. Launch desktop apps with the proxy you choose.**

**English** · [简体中文](README.zh-CN.md) · [Downloads & versions](https://github.com/Serenbuild/ViaAnything/releases) · [Report an issue](https://github.com/Serenbuild/ViaAnything/issues) · [MIT License](LICENSE)

ViaAnything is a **lightweight, privacy-first, cross-platform desktop proxy launcher**. Assign reusable local HTTP / SOCKS5 profiles to individual apps and start them with the chosen proxy settings **without changing the system-wide proxy**. Its React, TypeScript, Tailwind and shadcn-style UI has a minimal rose theme and instant Simplified Chinese / English switching.

<p align="center">
  <img src="docs/images/home-en.png" width="900" alt="ViaAnything application list with three sample apps and their proxy profiles">
  <br>
  <sub>Home screen with sample data</sub>
</p>

> **Release status:** v0.1.4 ships native DMGs for Apple Silicon and Intel Macs. **Both are unsigned and not Apple-notarized: developer pre-releases, not a stable release.** The Intel build has not been tested on real Intel hardware. ViaAnything was formerly called LaunchAnything.

## Download and install
> **Prebuilt macOS developer DMGs:** [Apple Silicon arm64](https://github.com/Serenbuild/ViaAnything/releases/download/v0.1.4/ViaAnything_v0.1.4_macos_arm64_UNSIGNED.dmg) · [Intel x86_64](https://github.com/Serenbuild/ViaAnything/releases/download/v0.1.4/ViaAnything_v0.1.4_macos_x86_64_UNSIGNED.dmg) · [Downloads and SHA-256 checksums](https://github.com/Serenbuild/ViaAnything/releases/tag/v0.1.4). Pick the one for your chip. **They need macOS 14 or later; on macOS 12 and 13, use [v0.1.3](https://github.com/Serenbuild/ViaAnything/releases/tag/v0.1.3).** Use "Open Anyway" only if you trust the download and macOS blocks it as an unidentified developer.

### One-command Mac installation

**macOS Apple Silicon (M-series) users can install from the official source without first installing Git, Homebrew, Node.js or Rust.**

```bash
INSTALLER="$(mktemp "${TMPDIR:-/tmp}/viaanything-installer.XXXXXXXX")" && curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/Serenbuild/ViaAnything/main/scripts/install-macos.sh -o "$INSTALLER" && bash "$INSTALLER" --install --yes
```

With user authorization, this script checks the Mac architecture and prerequisites, installs user-local Node.js 22 (official SHA-256 verified) and Rust if missing, builds an immutable GitHub commit of ViaAnything and copies the APP into **`~/Applications/ViaAnything.app`**, then launches it. **This is a local source build, NOT a signed or notarized DMG.** The first native build may require 10–30+ minutes and multiple GB of disk space.

If **Xcode Command Line Tools** are missing, macOS displays Apple's standard installation dialog, which **the user must approve**. Wait for it to finish and **rerun the same command**. No sudo, Gatekeeper bypass or system-wide proxy changes are needed.

Review the [installer source](scripts/install-macos.sh) before executing remote code. `--yes` authorizes user-local dependency installation. For Codex, Claude Code and other Agents, inspect `bash "$INSTALLER" --check --json` and `--plan` first, then run `--install --yes --no-launch` with approval. Exit `20` indicates a necessary user interaction; retry afterward. See the bilingual [Agent installation runbook](docs/AGENT_INSTALL.md).

> Intel Macs can download the native x86_64 DMG. No Windows release exists yet, and Windows **must not** use this macOS script. A signed and notarized Stable Release is still to come.

## Features

- **Application launchpad:** a remembered proxy per app. Accepts macOS `.app` bundles.
- **Reusable proxy profiles:** HTTP / SOCKS5, local or remote host and port, bypass hosts.
- **Three launch modes:** environment variables, Chromium / Electron flags, or combined.
- **Native process launching:** Rust validates requests; macOS uses Swift/AppKit LaunchServices.
- **Safer defaults:** refuse to launch when a proxy TCP port is unreachable; isolate inherited proxy environment; guard against silently reusing an already-running target.
- **Local-first:** versioned on-device JSON settings; no account and no telemetry. If the settings file is damaged, the app says so and can back it up before resetting.
- **Bilingual and efficient:** persistent 简体中文 / English selection; errors explain in either language what to do next; Mac shortcuts `⌘ K` to search and `⌘ N` to add an app.

## Everyday use

1. Start a local HTTP or SOCKS5 listener in Shadowrocket, Clash, v2rayN, Xray or another proxy client.
2. In **Proxy profiles**, enter the actual protocol, host and port, then test local TCP connectivity.
3. Add the target application, assign its proxy and choose a launch mode. **Fully quit the app and its background processes** before launching it with ViaAnything.
4. Verify real proxy behavior using the target application's network logs, requests or egress IP.

| Launch mode | Injected settings | Best for |
|---|---|---|
| Environment | `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, etc. | Programs and child processes that respect proxy environment variables |
| Chromium flags | `--proxy-server`, `--proxy-bypass-list` | Chromium / Electron applications honoring startup flags |
| Combined | Both | Testing compatibility with mixed networking stacks; **not transparent enforcement** |

**SOCKS5 compatibility:** Some applications support `socks5h://` to request proxy-side DNS, whereas Chromium expects `socks5://`. Certain Electron components reject `socks5h://`; an independently verified local HTTP / mixed proxy listener may work better for those apps. See the [Antigravity proxy compatibility notes](docs/antigravity-proxy.md).

**Limitations:** A reachable TCP port and a successfully started process do **not** prove that all application traffic uses the configured proxy. ViaAnything is not a VPN, firewall, transparent proxy or traffic interception system, and it does not change global proxy settings or install a network extension.

## Developers: run from source

This section is for contributors. **Apple Silicon developer testers can use the unsigned downloadable Pre-release; ordinary users should prefer a future signed/notarized Stable Release.**

### macOS Apple Silicon

Requires macOS 14+, Node.js 22+, stable Rust and Xcode Command Line Tools. Install missing prerequisites only:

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

Use the **separate native ViaAnything window** opened by `npm run dev`. Chrome at `http://127.0.0.1:1420` only renders Vite; it cannot access Tauri native settings or launch IPC.

Build an unsigned local `.app` / `.dmg`:

```bash
npm run build
```

### macOS Intel

On an Intel Mac with the same developer tools:

```bash
npm ci
rustup target add x86_64-apple-darwin
npm run build:macos-intel
npm run verify:macos-intel
```

See the [Intel build guide](docs/INTEL_PREVIEW.md).

### Tests and architecture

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

Stack: **Tauri 2.12 / Rust, Swift/AppKit on macOS, React 19 / TypeScript / Tailwind / Radix (shadcn conventions)**. Development follows **SDD + TDD**: specification and acceptance criteria, tests, implementation and refactoring, CI, then physical-device verification.

Documentation: [Architecture and security](docs/architecture.md) · [Test strategy](docs/test-plan.md) · [Engineering contract](AGENTS.md) · [Theme tokens](docs/design/color-tokens.md) · [Release and signing plan](docs/RELEASING.md).

## Branch and release policy

- `main`: native Apple Silicon and Intel builds with a shared UI.
- **Releases:** drafted manually from `main`; installers, checksums and signing status are reviewed first. Only unsigned pre-releases exist so far.

**Privacy:** Never post access tokens, cookies, credentials or raw sensitive logs in Issues. The macOS launch helper must run outside App Sandbox to inject new-process settings. Cloud sync, credential storage and forced packet interception are not part of this version.

[MIT License](LICENSE) · [Open an issue](https://github.com/Serenbuild/ViaAnything/issues)

## Experimental branch · Integrated M0

On Apple Silicon macOS 14+, run `bash native/m0/build.sh` then
`native/m0/build/Prototype`. Choose a source and preview the next check for
either binding. No real endpoints, apps or kernels are started. Only the
optional source choice persists. Uncheck **Remember my choice** to clear it.
Close the window to exit. See the [measurement procedure](tools/m0/README.md).
The original launcher, installer and settings remain untouched.
