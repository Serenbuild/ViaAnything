# GitHub Release and signing policy / Release 与签名规范

[中文](#中文) · [English](#english)

## 中文

ViaAnything 面向普通用户的分发方式应是 GitHub **Releases 下载页**，而不是要求安装 Node.js、Rust、Git 等开发工具。

**当前状态：** `main` 包含 macOS Apple Silicon 与 Intel 构建。目前只发布未签名 Pre-release，尚无签名/公证的正式稳定版。

### 用户本地快捷安装（无需签名公证的替代方案）

macOS Apple Silicon 用户可选择[官方源码安装脚本](../scripts/install-macos.sh)在本机编译，无需预先安装 Node/Rust/Git。该脚本只安装用户目录内的工具链和应用，不关闭 Gatekeeper、不更改系统代理；首次 Xcode CLT 仍需用户通过系统安装窗口确认。详见 [Agent 安装手册](AGENT_INSTALL.md)。

**重要区别：** 这种做法可以避免分发未签名二进制文件，但需要联网、数 GB 空间与数十分钟编译，并非签名和公证的等价替代。面向普通用户的**稳定版 DMG** 仍须依照下面检查项完成签名、公证和真机安装验收。维护者可另行明确授权公开未签名 **Pre-release**，但必须在标签、安装包文件名、下载说明中突出测试属性和安全限制。

### 先生成 Apple Silicon Draft Release

1. 先将 README、发布规格和 `.github/workflows/release-draft.yml` 合并到 `main`，等待仓库的常规 CI 通过。
2. GitHub → **Actions** → **Prepare macOS release draft** → **Run workflow**。
3. 选择 `main`、填写版本标签 `v<版本号>`（须与 package/Tauri 版本一致，并已有 `docs/releases/v<版本号>.md`），执行。工作流分成两个任务：
   - `build` 只有读取权限。它检查标签、package/Tauri 版本和运行架构，按锁文件安装依赖，跑完 CI 的全部测试，再编译应用并上传临时 Artifact。
   - `publish` 有写入权限，但不运行项目代码和依赖。它核对文件名与 SHA-256，再创建草稿。
4. 得到 `ViaAnything_v<版本号>_macos_arm64_UNSIGNED.dmg`、`..._app.zip` 和 `SHA256SUMS.txt`，以及一个 **Draft + prerelease**（仅维护者可审核的草稿）。标签或同名 Release（含草稿）已存在时，工作流会停止；要重新生成，请先删除旧草稿。
5. 打开 **Releases** 草稿，核对文件名称、SHA256、发布说明和安全状态。未经签名、公证及安装验收，**不得直接将草稿发布为公开 Stable Release**。

Intel 安装包不在这个草稿里：在同一提交上运行 **macOS Intel x86_64 unsigned developer preview**，把产物加进草稿，并合并两份 `SHA256SUMS.txt`。两边必须出自同一个提交；其中一边需要改代码时，删掉草稿，两边都重新构建。

如果任务在排队约 15 分钟后失败、一个步骤都没有执行，并提示 “The job was not acquired by Runner”，说明 GitHub 当时没有空闲的 macOS 机器。用 **Re-run failed jobs** 重跑即可。

执行期间的 GitHub Actions Artifact 是临时构建产物，不代替稳定下载链接。草稿 Release 不会对普通用户显示为可下载版本。

### 依赖版本与锁文件

`package-lock.json` 和 `src-tauri/Cargo.lock` 固定了全部直接和间接依赖。CI、发布流程、源码安装脚本和 `npm run build` 都只按锁文件安装；锁文件与 `package.json` 或 `Cargo.toml` 不一致时会直接失败，不会自动更新。

| 要做的事 | 命令 |
|---|---|
| 安装依赖 | `npm ci` |
| 改版本号（先改 `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 三处） | `npm install --package-lock-only`，再执行 `cargo update --workspace --manifest-path src-tauri/Cargo.toml` |
| 更新一个 npm 依赖 | `npm install --save-exact <包>@<版本>`；开发依赖加 `--save-dev` |
| 更新一个 Rust 依赖 | `cargo update --manifest-path src-tauri/Cargo.toml -p <包>` |
| 查看已知漏洞 | `npm audit --registry=https://registry.npmjs.org` |

- 锁文件要和清单文件放在同一个提交里，并检查差异中只有预期的包。
- 仓库的 `.npmrc` 让 `package-lock.json` 只记录完整性哈希，不记录下载地址，所以使用公司镜像也不会把内网地址带进仓库。
- 如果拉取代码时 Git 提示未跟踪的锁文件会被覆盖，先删除本地那份再拉取。
- GitHub Actions 固定到完整提交，注释里写明版本；更新时两处一起改。

### 无开发者证书时：公开未签名 Pre-release（开发者测试）

经维护者确认后，可将 Draft Release 作为未签名 **Pre-release** 公开：文件名含 `UNSIGNED`，发布说明要求 SHA-256 校验并明确未经过 Apple Developer ID 签名及公证。它**不等于正式稳定发行**。macOS 初次启动可按 Apple 官方指引，在“隐私与安全性”中仅对这个应用选择“仍要打开”；**不建议全局关闭 Gatekeeper、SIP 或清除隔离属性**。

### 真正面向普通用户公开前必须完成

- [ ] 配置 Apple Developer ID Application 签名证书与对应 Tauri 打包签名流程；证书和密码只通过 GitHub Secrets/环境密钥保管。
- [ ] 将 DMG 与应用包按 Apple 流程公证并完成 stapling；通过 `spctl`、`codesign`、`xcrun stapler validate` 验证分发工件。
- [ ] 在**全新普通用户 macOS 环境**，从 Release 下载 DMG、拖入 Applications、打开、持久化代理配置、启动受控测试 APP，检查 Gatekeeper 是否无额外绕过操作。
- [ ] 生成与已签名最终工件匹配的 SHA256SUMS；验证 release assets 与构建提交一致。
- [ ] 如需 Windows/Intel 一同上线：先分别完成真实系统验收、代码签名（Windows）、macOS Intel 公证，再合并到稳定分支，统一 Release 版本号与平台下载文件命名。
- [ ] 经过人工检查后再将 Draft Release 发布为正式公开版。

不推荐用户执行 `xattr -cr` 或关闭 Gatekeeper 来绕过安全检查。Windows 未签名安装包可能出现 SmartScreen 阻止，需要后续 Authenticode 签名策略。

## English

GitHub **Releases** should be the primary distribution channel for non-technical users. They should not need to install Git, Rust, Node or build from source.

`main` contains the Apple Silicon and Intel macOS builds. Only unsigned pre-releases are published; a signed and notarized Stable Release is still pending.

### Alternative: user-local source bootstrap

Apple Silicon users may build and install from source through the [official macOS installer script](../scripts/install-macos.sh) without preinstalling Git, Rust or Node. The Apple Xcode Command Line Tools dialog remains user-mediated. The bootstrap does not disable Gatekeeper or alter system proxy settings. See the [bilingual Agent installation runbook](AGENT_INSTALL.md).

This is not an equivalent substitute for a signed and notarized DMG. Native compilation may take 10–30+ minutes and multiple GB of disk, and distributing a prebuilt installer still requires signing and notarization.

### Prepare the Apple Silicon draft

1. Merge README/release workflow/specification to `main`; wait for CI.
2. GitHub → **Actions** → **Prepare macOS release draft** → **Run workflow** on `main`, version `v<version>` (must match package/Tauri versions and have `docs/releases/v<version>.md`).
3. The workflow has two jobs:
   - `build` can only read. It verifies the tag, the versions and the architecture, installs the locked dependencies, runs every CI test, builds the unsigned arm64 DMG and ZIP with `SHA256SUMS.txt` and uploads them as an artifact.
   - `publish` can write, but runs no project code and no dependencies. It checks the file names and checksums, then creates a **draft prerelease**. An existing tag or release, drafts included, stops it; delete an old draft before you run the workflow again.
4. Review the draft and checksums. **Do not publish** as a public stable release while the artifacts are unsigned, unnotarized or untested on a fresh Mac.

The Intel packages are not part of this draft. Run **macOS Intel x86_64 unsigned developer preview** on the same commit, add its files to the draft and merge the two `SHA256SUMS.txt` files. Both must come from the same commit: if one of them needs a code change, delete the draft and build both again.

If a job fails after waiting for about 15 minutes, without having run a single step, and says "The job was not acquired by Runner", GitHub had no free macOS machine. Use **Re-run failed jobs**.

### Dependency versions and lock files

`package-lock.json` and `src-tauri/Cargo.lock` fix all direct and indirect dependencies. CI, the release workflow, the source installer and `npm run build` install only what they list. When a lock file does not match `package.json` or `Cargo.toml`, they fail instead of updating it.

| Task | Command |
|---|---|
| Install the dependencies | `npm ci` |
| Change the version (first in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`) | `npm install --package-lock-only`, then `cargo update --workspace --manifest-path src-tauri/Cargo.toml` |
| Update an npm dependency | `npm install --save-exact <package>@<version>`, with `--save-dev` for a development dependency |
| Update a Rust dependency | `cargo update --manifest-path src-tauri/Cargo.toml -p <package>` |
| List known vulnerabilities | `npm audit --registry=https://registry.npmjs.org` |

- Commit a lock file together with its manifest, and check that the diff only contains the packages you expect.
- `.npmrc` makes `package-lock.json` record integrity hashes without download addresses, so a private mirror never ends up in the repository.
- If Git refuses to pull because an untracked lock file would be overwritten, delete your local copy first.
- GitHub Actions are pinned to a full commit with the version in a comment. Update both together.

### Public unsigned Pre-release for developer testing

After maintainer review, the draft may be published as an **unsigned, unnotarized pre-release** with `UNSIGNED` file names, SHA256 checksums and per-app **Privacy & Security → Open Anyway** guidance. It is **not a stable release** and does not replace signing or notarization.

### Public release checklist

- [ ] Configure Apple Developer ID Application signing using securely managed certificates/secrets.
- [ ] Notarize and staple the final application/DMG; verify via codesign, spctl and stapler.
- [ ] Complete end-user clean-machine installation and functional smoke test (including proxy profile persistence, port checks, and controlled app launch).
- [ ] Regenerate SHA256SUMS from final signed artifacts and confirm release tag ↔ source commit provenance.
- [ ] For Windows/Intel: separately pass genuine target-device acceptance; Windows Authenticode signing and Apple Intel notarization are required for non-expert-friendly installs.
- [ ] Perform a final manual review before publishing the draft.

Do not tell users to disable Gatekeeper or Windows SmartScreen to install preview artifacts.
