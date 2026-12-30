# M0 · Apple Silicon 实验记录

范围见 [SDD-031](../../docs/specs/031-native-baseline.md) 和 [ADR-0003](../../docs/adr/0003-native-baseline.md)。下列结果均**待真机验证**。不把原型当完整产品，不从 Linux、模拟样例或托管 CI 推导内存结论。

## 固定输入

* 仅 macOS 14+ 原生 arm64，同一机器、电源和系统，关闭无关负载。记录机型、物理内存、系统构建、Xcode、Rust ≥1.90、Git SHA、编译耗时、二进制大小和进程归属。两版分别在仓库根目录运行 `time bash native/m0/build.sh`。脚本测试 Rust、Swift ABI 和原型自检，采样执行脚本自身 1 秒。产物 `native/m0/build/Prototype` 不依赖 Node。退出后删除该 build 目录即可。
* 对照为 main 58d55487221a05a19d90abb94418294043eecfcb 的原版发布构建与 [v2rayN 7.25.6 arm64](https://github.com/2dust/v2rayN/releases/download/7.25.6/v2rayN-macos-arm64.zip)（官方资产 SHA-256 `b68f35ad7897eef2c5feaf076feca81fc375083745dabd2312793d8e4f9c8862`）。同核对照固定 [Xray v26.12.22](https://github.com/XTLS/Xray-core/releases/download/v26.12.22/Xray-macos-arm64-v8a.zip)。归档和可执行文件的摘要在 [校验脚本](check-xray.sh)，分别比对 GitHub Release 资产摘要与经核验归档内的 xray。不要使用其他包或跳过签名检查。
* 运行 `bash tools/m0/check-xray.sh "$HOME/Downloads/Xray-macos-arm64-v8a.zip"`。只对四组内置假数据执行 Xray 配置检查，不监听、不导入用户节点。HTTP 127.0.0.1:10809，SOCKS5 127.0.0.1:10808。VLESS TCP/TLS（encryption none）、VMess WS/TLS（/m0、auto、alterId 0）、Trojan TCP/TLS、Shadowsocks TCP/aes-256-gcm。域名固定 example.invalid。生成器只接收四个样例名；未知名称或附加参数失败。配置通过不证明节点可达。
* 单独测 Xray 时使用上述已核对摘要及架构的可执行文件，在隔离测试账户将 `crates/proxy-core/target/release/examples/fixture vless` 的 stdout 管道接至该文件的 `run -format json -config stdin:`。确认端口空闲、监听归属及仅回环后采样空闲下限。结束用前台 Ctrl-C，复查原 PID 和端口。不得用假域名测流量。真实回放另用受控会话输入，不留凭据，固定节点、DNS、路由、连接数、流量序列和系统代理状态。

## 每轮操作

1. 分别记录空载、单独 Xray、v2rayN 管理层和同核组合、原 ViaAnything（主程序、WebKit、辅助进程）、两个原生原型。先核实所有 PID 和进程开始时间，将 CSV 列顺序按组件写入记录。只传产品 PID，不传采样工具、外部服务或目标应用。对照 A/B/C 按任务书 §04 分组，目标应用和外部服务仍保留在整机数据中。
2. 组合启动前运行 blank，启动后预热 120 秒。在固定进程组上执行下列相应命令，每次使用新文件名。示例中的 shell 变量由操作者按本轮进程设置。用 Instruments 从启动前跟踪至退出后，记录开窗、浏览、编辑、换节点、日志、关窗、退出的时间标记及残留；原型不具备的动作写「待验证」。动态创建、退出或短命的辅助进程必须单列并补测，不能只取主进程。close 仅用于关窗后仍驻留的同一组进程。

   ```bash
   umask 077
   mkdir -p m0-results
   m=tools/m0/target/aarch64-apple-darwin/release/m0
   "$m" blank >m0-results/base.csv 2>m0-results/base.txt
   # 启动组合并预热，再按实际 PID 数量传参
   "$m" background "$APP_PID" "$CORE_PID" >m0-results/idle.csv 2>m0-results/idle.txt
   "$m" view "$APP_PID" "$CORE_PID" >m0-results/view.csv 2>m0-results/view.txt
   "$m" close "$APP_PID" "$CORE_PID" >m0-results/close.csv 2>m0-results/close.txt
   ```
3. 只接受退出码 0 且 stderr 含 complete 的记录。blank 180 秒 36 点，background（空闲及持续流量分测）和 view 各 600 秒，整机 120 点，进程每 100 ms 一组。close 30 秒，标注实际关窗时刻至稳定回落的用时。采样器不枚举其他应用，不记录 PID、路径或命令行。CPU 列是进程累计用户和系统 Mach 时间之和，按 mach_timebase_info 换算差值，结合 Instruments 复核。记录吞吐、延迟和启动/交互时间。
4. 用每个时刻的 ri_phys_footprint 合计，单列共享误差与分项，保留原始字节。报告中位数、P95、峰值、超额和超额采样点数 × 100 ms。对照 Instruments 捕获的瞬态，以更高峰值核对 15/20 MB。整机列用 (internal − purgeable + wired + compressor) × 页大小估算，另记压缩、交换和压力原值。与活动监视器的已使用内存核对差异，记录估算偏差和采样器开销。严禁用进程 RSS 代替。
5. 每轮整机增量为稳态中位数减本轮 blank 中位数。相同流程无产品另测空白漂移。每种状态交替 AB/BA 至少五对，运行 `"$m" compare "$pair1" "$pair2" "$pair3" "$pair4" "$pair5"`。每个参数为逗号分隔的「对照增量,候选增量,空白漂移」十进制 MB，顺序与执行先后无关。按配对差中位数与空白绝对值中位数初筛；波动重叠或归属不清仍记「无法判定」并复测。

| 对象 | 进程组及共享误差 | 中位/P95/峰值 MB | 超额 MB / 时长 | 整机增量 / 空白漂移 | CPU / 延迟 / 吞吐 | 证据 |
|---|---|---|---|---|---|---|
| Xray 单独、v2rayN 同核 | 待验证 | — | — | — | — | — |
| 原版开窗、关窗、退出 | 待验证 | — | — | — | — | — |
| 原生菜单、管理窗、退出 | 待验证 | — | — | — | — | — |
| 原生启动选择、主窗、退出 | 待验证 | — | — | — | — | — |

仅存脱敏数据。额外测试 100 次开关窗、100 次启停、20 次切换失败恢复及 24/168 小时长测均待验证。
