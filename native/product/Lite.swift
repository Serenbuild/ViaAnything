import AppKit
import Security
import SystemConfiguration

struct Product {
    static let lite = true
    static let name = "Via Lite"
    static let otherID = "dev.serenbuild.viaintegrated.test"
    var enabled = true
    let launching = false
    var managed = false
    static func tests() { Snapshot.test() }
}

private enum NetworkSettings {
    static let file = FileManager.default.urls(for:.applicationSupportDirectory,in:.userDomainMask)[0]
        .appendingPathComponent("dev.serenbuild.vialite.test/proxy-recovery.json")
    static var pending: Bool { FileManager.default.fileExists(atPath:file.path) }
    enum Failure: Error { case unavailable }

    static func services() -> [(id:String, name:String)] {
        guard let prefs = SCPreferencesCreate(nil,"Via Lite" as CFString,nil),
              let network = SCNetworkSetCopyCurrent(prefs),
              let services = SCNetworkSetCopyServices(network) as? [SCNetworkService] else { return [] }
        return services.compactMap { service in
            guard SCNetworkServiceGetEnabled(service),
                  let id = SCNetworkServiceGetServiceID(service),
                  let name = SCNetworkServiceGetName(service),
                  SCNetworkServiceCopyProtocol(service,kSCNetworkProtocolTypeProxies) != nil else { return nil }
            return (id as String,name as String)
        }
    }

    static func change(_ id: String, _ edit: ([String:Any]) throws -> [String:Any]) throws {
        var auth: AuthorizationRef?
        guard AuthorizationCreate(nil,nil,[],&auth) == errAuthorizationSuccess,
              let token = auth else { throw Failure.unavailable }
        defer { AuthorizationFree(token,[]) }
        guard let prefs = SCPreferencesCreateWithAuthorization(nil,"Via Lite" as CFString,nil,token),
              SCPreferencesLock(prefs,false) else { throw Failure.unavailable }
        defer { SCPreferencesUnlock(prefs) }
        guard let service = SCNetworkServiceCopy(prefs,id as CFString),
              let proto = SCNetworkServiceCopyProtocol(service,kSCNetworkProtocolTypeProxies),
              SCNetworkProtocolGetEnabled(proto) else { throw Failure.unavailable }
        let old = SCNetworkProtocolGetConfiguration(proto) as? [String:Any] ?? [:]
        let values = try edit(old)
        guard SCNetworkProtocolSetConfiguration(proto,values as CFDictionary),
              SCPreferencesCommitChanges(prefs), SCPreferencesApplyChanges(prefs) else { throw Failure.unavailable }
    }

    static func enable(_ id: String, _ ports: Ports) throws {
        try change(id) { current in
            guard !pending, let snapshot = Snapshot(id,current,ports) else { throw Failure.unavailable }
            try FileManager.default.createDirectory(at:file.deletingLastPathComponent(),
                                                    withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
            try JSONEncoder().encode(snapshot).write(to:file,options:.atomic)
            return snapshot.apply(to:current)
        }
    }

    static func restore() throws {
        let saved = try JSONDecoder().decode(Snapshot.self,from:Data(contentsOf:file))
        try change(saved.service, saved.restore)
        try FileManager.default.removeItem(at:file)
    }
}

extension App {
    func startProduct() {
        refresh()
        if NetworkSettings.pending && dialog(tr("Restore saved network settings?","恢复上次的网络设置？"),
          tr("A stopped proxy may interrupt traffic. Restore fields still set by Via Lite.",
             "异常退出后，代理端口失效可能影响网络。只恢复仍与 Via Lite 写入值一致的字段。")) == 0 {
            recover()
        }
    }

    var proxyTitle: String {
        if NetworkSettings.pending {
            return product.managed ? tr("Turn off system proxy","关闭系统代理") : tr("Recover system proxy…","恢复系统代理…")
        }
        return tr("Enable system proxy…","开启系统代理…")
    }

    func productMenu(_ menu: NSMenu) {
        menu.addItem(withTitle:proxyTitle,action:#selector(systemProxy),keyEquivalent:"").target = self
    }
    func productControls(_ stack: NSStackView) {
        stack.addArrangedSubview(row(label(Product.name,title:true),button(proxyTitle,#selector(systemProxy))))
    }
    func impactText() -> String {
        tr("Applications using these ports may lose connectivity. Switching nodes keeps the same ports.",
           "使用这些端口的应用可能断网。切换节点会沿用当前端口。")
    }

    func restoreNetwork() {
        if product.managed { recover() }
    }

    private func recover() {
        do {
            try NetworkSettings.restore()
            product.managed = false
            record(tr("Network settings restored where unchanged.","已恢复未被其他程序修改的网络设置。"))
        } catch {
            notice(tr("Recovery failed. Check Proxies in Network Settings, then retry.",
                      "恢复失败。请检查系统网络设置中的代理，然后重试。"))
        }
    }

    @objc func systemProxy() {
        guard !busy else { return }
        if NetworkSettings.pending {
            if dialog(tr("Restore matching system proxy fields?","恢复仍匹配的系统代理字段？")) == 0 { recover() }
            return
        }
        guard session != nil else { notice(tr("Connect first.","请先连接。")); return }
        let services = NetworkSettings.services()
        guard !services.isEmpty else { notice(tr("No available service.","没有可用的网络服务。")); return }
        let choice = popup(services.map { $0.name },0,tr("Network service","网络服务"))
        guard dialog(tr("Change proxies for one service?","修改一个网络服务的系统代理？"),
                     tr("All apps using this service’s HTTP, HTTPS and SOCKS settings may be affected. Previous fields will be saved.",
                        "将影响使用该网络服务 HTTP、HTTPS、SOCKS 设置的所有应用。会先保存原值。"),[choice]) == 0,
              services.indices.contains(choice.indexOfSelectedItem) else { return }
        let service = services[choice.indexOfSelectedItem]
        connect { ok in
            guard ok else { return }
            do {
                try NetworkSettings.enable(service.id,self.ports)
                self.product.managed = true
                self.record(tr("System proxy enabled for the selected service.","已开启所选服务的系统代理。"))
            } catch {
                if NetworkSettings.pending { self.recover() }
                notice(tr("Cannot change proxies. Check permissions or PAC. Local ports are still usable.",
                          "无法修改代理，请检查权限或 PAC。仍可使用本地端口。"))
            }
        }
    }
}
