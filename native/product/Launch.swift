import AppKit
import Network

@MainActor
private final class Reachability {
    private let connection: NWConnection
    private var completion: ((Bool) -> Void)?
    init(_ proxy: Endpoint, completion: @escaping (Bool) -> Void) {
        self.completion = completion
        let host = proxy.host.trimmingCharacters(in:CharacterSet(charactersIn:"[]"))
        connection = NWConnection(host:NWEndpoint.Host(host),port:NWEndpoint.Port(rawValue:UInt16(proxy.port))!,using:.tcp)
    }
    func run() {
        connection.stateUpdateHandler = { [weak self] state in
            DispatchQueue.main.async {
                switch state {
                case .ready: self?.finish(true)
                case .failed, .cancelled: self?.finish(false)
                default: break
                }
            }
        }
        connection.start(queue:.main)
        DispatchQueue.main.asyncAfter(deadline:.now()+5) { self.finish(false) }
    }
    private func finish(_ ok: Bool) {
        guard let callback = completion else { return }
        completion = nil
        connection.stateUpdateHandler = nil
        connection.cancel()
        callback(ok)
    }
}

extension App {
    var unreachable: String {
        tr("TCP unavailable. Check the proxy service, host and port. Launch stopped.",
           "TCP 不可达，请检查代理服务、地址和端口。已停止启动。")
    }

    @objc func testExternal() {
        guard !busy, product.saved.profiles.indices.contains(product.profile) else { return }
        let endpoint = product.saved.profiles[product.profile]
        guard endpoint.valid() else { return }
        checking = true
        let start = ProcessInfo.processInfo.systemUptime
        record(tr("Checking external TCP…","正在检查外部 TCP…"))
        Reachability(endpoint) { ok in
            self.checking = false
            let ms = Int((ProcessInfo.processInfo.systemUptime-start)*1000)
            self.record(ok ? tr("TCP reachable","TCP 可达") + " · \(ms) ms" : self.unreachable)
        }.run()
    }

    @objc func launchSelected() {
        guard !updating, !checking, !product.damaged, ensureFresh(), product.saved.apps.indices.contains(product.app) else { return }
        let entry = product.saved.apps[product.app]
        guard !product.queue.contains(where:{ $0.id == entry.id }) else { return }
        let action = via_launch_step(product.enabled ? 1 : 0,entry.internalRoute ? 1 : 0, selected == nil ? 0 : 1)
        if action == UInt32(VIA_ASK_ENABLE) {
            switch dialog(tr("This app uses the built-in proxy","该应用绑定了内置代理"),
                          buttons:[tr("Enable built-in","启用内置代理"),tr("Bind external","改绑外部代理"),tr("Cancel","取消")]) {
            case 0: product.enabled = true; product.persistChoice(); refresh()
            case 1: appEditor(product.app,externalOnly:true); return
            default: return
            }
        }
        if entry.internalRoute && selected == nil {
            record(tr("Import or select a node, then launch again.","请导入或选择节点，再启动应用。"))
            return
        }
        guard verifiedURL(entry) != nil else { return }
        product.queue.append(entry)
        nextLaunch()
    }

    // Exactly one LaunchServices request at a time. A failed start drains all
    // queued built-in requests without retrying or touching external entries.
    private func nextLaunch() {
        guard !product.opening, let entry = product.queue.first else { return }
        product.opening = true
        guard let proxy = product.saved.endpoint(for:entry,port:ports.http),
              proxy.valid(path:entry.appPath,mode:entry.mode) else {
            finishLaunch(tr("Review this binding.","请检查应用绑定。"))
            return
        }
        if entry.internalRoute {
            connect { ok in
                guard ok else {
                    self.product.queue.removeAll(where:{ $0.internalRoute })
                    self.product.opening = false
                    self.nextLaunch()
                    return
                }
                self.open(entry,proxy)
            }
        } else {
            record(tr("Checking bound TCP endpoint…","正在检查绑定的 TCP 端点…"))
            Reachability(proxy) { ok in
                if ok { self.open(entry,proxy) }
                else { self.finishLaunch(self.unreachable) }
            }.run()
        }
    }

    private func verifiedURL(_ entry: Entry) -> URL? {
        let url = URL(fileURLWithPath:entry.appPath).resolvingSymlinksInPath()
        guard url.pathExtension == "app", let id = Bundle(url:url)?.bundleIdentifier else {
            record(tr("App missing. Edit its path.","找不到应用，请修改路径。"))
            return nil
        }
        guard NSRunningApplication.runningApplications(withBundleIdentifier:id).isEmpty else {
            record(tr("Already running. Quit it before launching again.","应用已运行，请先退出后重试。"))
            return nil
        }
        return url
    }

    private func open(_ entry: Entry, _ proxy: Endpoint) {
        guard ensureFresh(), product.saved.apps.contains(entry),
              let url = verifiedURL(entry) else { finishLaunch(nil); return }
        guard !entry.internalRoute || (session?.connection.ports == ports && product.enabled) else {
            finishLaunch(tr("Core is unavailable.","内核不可用。"))
            return
        }
        let plan = proxy.plan(for:entry.mode)
        let config = NSWorkspace.OpenConfiguration()
        config.environment = plan.environment
        config.arguments = plan.arguments
        config.createsNewApplicationInstance = true
        config.activates = true
        let token = UUID()
        product.launchToken = token
        DispatchQueue.main.asyncAfter(deadline:.now()+30) {
            guard self.product.launchToken == token else { return }
            self.product.queue = [entry]
            self.finishLaunch(tr("Launch timed out. Check running apps before retrying.",
                                 "启动超时，重试前请检查应用是否已运行。"))
        }
        NSWorkspace.shared.openApplication(at:url,configuration:config) { running, error in
            DispatchQueue.main.async {
                guard self.product.launchToken == token else { return }
                if let running, error == nil {
                    if entry.internalRoute { self.product.active[running.processIdentifier] = entry.name }
                    self.finishLaunch(tr("App opened. Traffic not verified.","应用已启动，尚未核验实际流量。"))
                } else {
                    self.finishLaunch(tr("Launch refused. Check application permissions.","启动被拒绝，请检查应用权限。"))
                }
            }
        }
    }

    private func finishLaunch(_ note: String?) {
        product.launchToken = nil
        product.queue.removeFirst()
        product.opening = false
        if let note { record(note) }
        nextLaunch()
    }
}
