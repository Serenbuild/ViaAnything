import AppKit
import Darwin

@main @MainActor
final class App: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var product = Product()
    var status: NSStatusItem?
    var panel: NSWindow?
    var nodes: [Node] = []
    var selected: Int?
    var ports = Ports("10809","10808")!
    var session: CoreSession? {
        didSet {
            let center = NSWorkspace.shared.notificationCenter
            center.removeObserver(self,name:NSWorkspace.didWakeNotification,object:nil)
            if session != nil {
                center.addObserver(self,selector:#selector(woke(_:)),name:NSWorkspace.didWakeNotification,object:nil)
            }
        }
    }

    @objc private func woke(_ event: Notification) {
        // Local verification only. A failed check never starts another core.
        guard !busy, session != nil else { return }
        connect { _ in }
    }

    var gate = Gate()
    var history: [String] = []
    var updating = false
    var checking = false
    var exercising = false
    let worker = DispatchQueue(label:"via.core")
    var busy: Bool { gate.busy || checking || updating || product.launching }

    static func main() {
        signal(SIGPIPE,SIG_IGN)
        if CommandLine.arguments.dropFirst().first == "--self-test" {
            sessionTests()
            Product.tests()
            return
        }
        if CommandLine.arguments.dropFirst().first == "--core-smoke" {
            coreSmoke()
            return
        }
        if let option = CommandLine.arguments.dropFirst().first,
           ["--window-cycles","--core-cycles","--soak-24","--soak-168"].contains(option) {
            exercise(option)
            return
        }
        let app = NSApplication.shared
        let delegate = App()
        app.setActivationPolicy(Product.lite ? .accessory : .regular)
        app.delegate = delegate
        withExtendedLifetime(delegate) { app.run() }
    }

    static func coreSmoke() {
        let target = sample
        do {
            let session = try Lease(target) { _ in }
            defer { session.stop() }
            precondition(session.check())
            do {
                let conflict = try Lease(target) { _ in }
                conflict.stop()
                fatalError("conflict missed")
            } catch CoreIssue.busy { }
        } catch { fatalError("loopback smoke failed") }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let id = Bundle.main.bundleIdentifier,
           let existing = NSRunningApplication.runningApplications(withBundleIdentifier:id)
            .first(where:{ $0.processIdentifier != ProcessInfo.processInfo.processIdentifier }) {
            existing.activate(options: [])
            NSApp.terminate(nil)
            return
        }
        installMenu()
        applyTheme()
        startProduct()
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        show()
        return true
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        if !Product.lite && session == nil && busy {
            notice(tr("Wait for the current operation.","请等待当前操作完成。"))
            return false
        }
        return true
    }

    func windowWillClose(_ notification: Notification) {
        panel = nil
        if !exercising && !Product.lite && session == nil && !busy { NSApp.terminate(nil) }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if gate.busy || product.launching {
            notice(tr("Finish the connection or launch first.","请等待连接或应用启动完成。"))
            return .terminateCancel
        }
        guard session == nil || confirmImpact() else { return .terminateCancel }
        disconnect()
        return .terminateNow
    }

    func record(_ message: String) {
        // Only bounded internal messages. Never include input, URLs, names or system errors.
        history.append(String(message.prefix(360)))
        if history.count > 120 { history.removeFirst() }
        refresh()
    }

    func confirmImpact() -> Bool {
        dialog(tr("Interrupt the current proxy?","中断当前代理连接？"),impactText()) == 0
    }

    func disconnect() {
        restoreNetwork()
        let old = session
        if old != nil { session = nil }
        old?.stop()
        refresh()
    }

    func lost(_ token: UUID) {
        guard !gate.busy, (session as? Lease)?.token == token else { return }
        disconnect()
        if panel == nil { show() }
        record(tr("Core exited. Check the ports and reconnect.","内核已退出。检查端口后请重新连接。"))
    }

    @objc func toggle() {
        guard !busy else { return }
        if session != nil {
            if confirmImpact() {
                disconnect()
                record(tr("Disconnected.","已断开。"))
                if !Product.lite && panel == nil { show() }
            }
        } else { connect { _ in } }
    }

    func connect(_ done: @escaping (Bool) -> Void) {
        guard product.enabled, let selected, nodes.indices.contains(selected) else {
            show()
            record(tr("Select a node first.","请先选择一个节点。"))
            done(false)
            return
        }
        guard gate.join(done) else { return }
        let target = Connection(node:nodes[selected],ports:ports)
        let previous = session
        if previous == nil, let other = NSRunningApplication.runningApplications(withBundleIdentifier: Product.otherID).first,
           !other.isTerminated && dialog(tr("Another Via app is open","另一版 Via 已打开"),
             tr("Two cores use extra memory. Use separate ports or reuse its external endpoint.",
                "双内核会额外占用内存，请分开端口或复用外部端点。")) != 0 {
            gate.drain().forEach { $0(false) }
            return
        }
        refresh()
        let onExit: (UUID) -> Void = { [weak self] id in self?.lost(id) }
        worker.async {
            let result = Transition.change(previous, to:target) { try Lease($0,onExit:onExit) }
            DispatchQueue.main.async {
                self.session = result.session
                let callbacks = self.gate.drain()
                if let lease = result.session as? Lease, !lease.running {
                    self.lost(lease.token)
                    callbacks.forEach { $0(false) }
                    return
                }
                if let issue = result.issue {
                    if result.session == nil { self.restoreNetwork() }
                    if self.panel == nil { self.show() }
                    if let restored = result.session {
                        self.selected = self.nodes.firstIndex(of: restored.connection.node)
                        self.record(tr("Switch failed. Previous node restored.","切换失败，已恢复原节点。"))
                    } else {
                        switch issue {
                        case .integrity: self.record(tr("Core verification failed. Replace the test bundle.","内核校验失败，请更换测试包。"))
                        case .busy: self.record(tr("Port in use. Change the ports, then retry.","端口被占用。请更改端口后重试。"))
                        case .failed: self.record(tr("Core or handshake failed. Check the node and retry.","内核或握手失败。请检查节点后重试。"))
                        }
                    }
                } else {
                    self.record(tr("Local handshake passed. Remote access untested.","本地握手通过，尚未测试远端。"))
                }
                callbacks.forEach { $0(result.issue == nil) }
            }
        }
    }

    @objc func quick(_ sender: NSMenuItem) { choose(sender.tag) }
    @objc func selectNode(_ sender: NSPopUpButton) { choose(sender.indexOfSelectedItem - 1) }

    func choose(_ index: Int) {
        guard !busy, index != selected else { refresh(); return }
        if session != nil {
            guard nodes.indices.contains(index), confirmImpact() else { refresh(); return }
            selected = index
            connect { _ in }
        } else {
            selected = nodes.indices.contains(index) ? index : nil
            refresh()
        }
    }

    @objc func addNode() { edit(nil) }
    @objc func editNode() {
        guard let selected else { notice(tr("Select a node.","请选择节点。")); return }
        edit(selected)
    }

    func edit(_ index: Int?) {
        guard !busy else { return }
        let title = input(index.map { nodes[$0].name } ?? "#\(nodes.count+1)",tr("Name","名称"))
        let link = input(index.map { nodes[$0].link } ?? "",tr("Share link","分享链接"),secure:true)
        guard dialog(tr("Session node","会话节点"),
                     tr("VLESS, Trojan, VMess or SS. Re-enter after quitting.",
                        "支持 VLESS、Trojan、VMess 和 SS。退出后需重新提供凭据。"),[title,link]) == 0 else { return }
        let name = title.stringValue.trimmingCharacters(in:.whitespacesAndNewlines)
        guard (1...40).contains(name.count), !name.contains("://"),
              let node = Node(link.stringValue,name:name) else {
            notice(tr("Invalid link or unsupported parameters.","链接无效或参数组合不受支持。"))
            return
        }
        if let index {
            if session != nil {
                guard confirmImpact() else { return }
                disconnect()
            }
            nodes[index] = node
        } else {
            guard nodes.count < 256 else { notice(tr("Maximum 256 nodes.","最多 256 个节点。")); return }
            nodes.append(node)
            if session == nil { selected = nodes.count-1 }
        }
        refresh()
    }

    @objc func deleteNode() {
        guard !busy, let index = selected else { return }
        guard session == nil ? dialog(tr("Remove selected node?","删除选中节点？")) == 0 : confirmImpact() else { return }
        if session != nil { disconnect() }
        nodes.remove(at:index)
        selected = nil
        refresh()
    }

    @objc func subscribe() {
        guard !busy else { return }
        let field = input("",tr("Subscription URL","订阅地址"),secure:true)
        guard dialog(tr("Refresh subscription","手动更新订阅"),
                     tr("HTTPS only. Replace session nodes after validation. Redirects are refused.",
                        "仅限 HTTPS，校验通过后替换会话节点。拒绝重定向。"),[field]) == 0 else { return }
        updating = true
        record(tr("Refreshing…","正在更新…"))
        Subscription { [weak self] updated in
            guard let self else { return }
            self.updating = false
            guard let updated else {
                self.record(tr("Refresh failed. Previous nodes kept.","订阅更新失败，已保留原节点。"))
                return
            }
            if self.session != nil {
                guard self.confirmImpact() else { self.record(tr("Cancelled.","已取消。")); return }
                self.disconnect()
            }
            self.nodes = updated
            self.selected = nil
            self.record(tr("Updated. Select a node.","已更新，请选择节点。"))
        }.fetch(field.stringValue)
    }

    @objc func editPorts() {
        guard !busy else { return }
        let h = input(String(ports.http),"HTTP"), s = input(String(ports.socks),"SOCKS5")
        guard dialog(tr("Loopback ports","回环端口"),"127.0.0.1",[label("HTTP"),h,label("SOCKS5"),s]) == 0 else { return }
        guard let new = Ports(h.stringValue,s.stringValue) else {
            notice(tr("Use different ports from 1 to 65535.","请填写 1 至 65535 之间的两个不同端口。"))
            return
        }
        if session != nil {
            guard confirmImpact() else { return }
            disconnect()
        }
        ports = new
        refresh()
    }

    @objc func testNode() {
        guard !busy, session != nil else { notice(tr("Connect first.","请先连接。")); return }
        connect { ok in
            guard ok else { return }
            let port = self.ports.http
            self.checking = true
            self.record(tr("Testing ","正在测试 ") + Lease.destination)
            self.worker.async {
                let (passed,ms) = Lease.test(port)
                DispatchQueue.main.async {
                    self.checking = false
                    self.record(Lease.destination + " · \(ms) ms · " +
                        (passed ? tr("HTTPS passed","HTTPS 成功") : tr("HTTPS failed","HTTPS 失败")))
                }
            }
        }
    }
}
