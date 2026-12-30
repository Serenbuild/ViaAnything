# Via native · arm64 test bundles / 原生测试包

**Test only.** macOS 14+ Apple Silicon. Ad-hoc signed, no Developer ID or notarization.
Build on that platform with Xcode tools and Rust 1.90+ from the checkout.
Download [Xray v26.12.22](https://github.com/XTLS/Xray-core/releases/download/v26.12.22/Xray-macos-arm64-v8a.zip)
([upstream source](https://github.com/XTLS/Xray-core/tree/v26.12.22), MPL-2.0,
license in Contents/Resources). Run
`bash native/build.sh "$HOME/Downloads/Xray-macos-arm64-v8a.zip"`. The script
checks hashes, performs offline config checks, builds the current variant and
tests both local listeners. It does not install the app or change network settings.
The ZIP and checksum are in native/build/artifacts. Verify with
`shasum -a 256 -c ViaLite-arm64-TEST.zip.sha256` (or use ViaIntegrated).
Keep Gatekeeper enabled.

* **Via Lite** — Open settings from the menu bar. Connect explicitly, copy
  loopback endpoints or switch nodes. System proxy is opt-in. If it fails,
  keep using the local endpoints. Disconnect before quitting. After a crash
  reopen the same build to review restoration before deleting it.
* **Via Integrated** — Start with an external proxy or enable the built-in
  source. Remembering a choice does not connect. Add an endpoint and select
  a .app and launch mode. Rebind explicitly. Import only a trusted v1
  state.json. Running apps keep their current settings. Closing while connected
  leaves menu controls. Quit to stop, then remove the test app to roll back.
* Use a single share link per node or manually refresh an HTTPS subscription
  (plain lines or standard Base64, 512 KiB, 256 links, no redirects).
  VLESS TCP/TLS without flow, Trojan TCP/TLS, VMess v2 WS/TLS auto and
  SIP002 Shadowsocks AES-256-GCM only. Give nodes non-secret labels.
  Credentials last for this session. Local handshake, the opt-in example.com
  request, exit IP and actual target traffic are separate observations.
  Never infer forced routing or a kill switch from a successful launch.

**仅供测试**。仅限 macOS 14+ Apple Silicon。测试包为本地临时签名，未经公证。
下载上方固定版本压缩包后执行上方构建命令，脚本校验摘要、架构并在本机测试双端口。
校验 ZIP 后再解压。无需更改 Gatekeeper、现有安装器或原版配置。

* 轻量版从菜单栏打开设置，导入节点后连接，可复制端点、换节点。系统代理默认关闭，
  需要单独确认。无权限时可手动使用回环端口。异常退出后先重新打开同一版本核对恢复，
  再退出并删除测试应用。若无法恢复，请在系统设置中逐服务核对代理，勿覆盖后续改动。
* 集成版默认外部，可记住来源、手动导入可信旧配置、编辑端点和应用、切换启动方式。
  内置绑定首次使用时才启动内核。不会改变已运行应用的环境。连接中关窗保留菜单栏，
  退出后删除测试包即可继续使用原版。两个测试包有独立标识。
* 仅支持上方四种组合。订阅仅手动 HTTPS，最多 512 KiB、256 个节点，不跟随重定向。
  请使用不含凭据的名称。节点与订阅地址仅本次会话有效。应用自行决定是否遵守代理设置。
  TCP、本地握手、用户触发的 HTTPS 测试、出口 IP 和应用实际流量需分别验证。

## Evidence still required / 待验证

Run [M0](../tools/m0/README.md) and taskbook §04–06 on one controlled Mac.
Include the app, via-guard, Xray, associated helpers and transient lsof/curl
costs. Record secret-free CSV, commit.txt, OS, configuration, errors, baseline
noise and A/B/C results. Check cold/warm start and 100 real window and core
cycles, 20 failed switches, 24/168-hour soak, force quit, sleep, network
change, port contention, auth denial and crash recovery. Verify no idle
built-in activity in external mode. Exercise migration and rollback against
copies. Capture traffic separately on a controlled destination. If the guard
itself is forcibly killed, check for a surviving Xray manually before retrying.
Do not use process-name kills. Do not waive the 15/20 MB limits.

### Optional local exercises / 本地压力测试

Run the app executable from Contents/MacOS on a dedicated test account.
Use one flag per invocation. `--window-cycles` opens and closes 100 windows,
`--core-cycles` runs 100 real start/check/stop cycles then holds a second
test core on 29818/29819 for 20 conflict/rollback checks. Exclude that phase
from single-core measurements. `--soak-24` and `--soak-168` run the synthetic
idle core with a local handshake once a minute for the specified hours.
Reserve 29808/29809 as well. These exercises do not exercise remote traffic.
Record actual footprints separately. For a forced-exit drill terminate only
the test app during soak, then verify the original guard and core PIDs and
both listeners disappear within five seconds. Never run this on a live session.
