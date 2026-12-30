import AppKit
import UniformTypeIdentifiers

@MainActor
final class Product {
    static let lite = false
    static let name = "ViaAnything"
    static let otherID = "dev.serenbuild.vialite.test"
    static let key = "rememberedProxySource"
    var enabled = false
    var remember = false
    var saved = Settings()
    var damaged = false
    var hadFile = false
    var app = 0
    var profile = 0
    var active: [Int32:String] = [:]
    var queue: [Entry] = []
    var opening = false
    var launchToken: UUID?
    var launching: Bool { opening || !queue.isEmpty }

    static func tests() {
        Settings.tests()
        precondition(via_launch_step(0,1,0) == UInt32(VIA_ASK_ENABLE))
        precondition(via_launch_step(1,0,0) == UInt32(VIA_CHECK_EXTERNAL))
    }

    func persistChoice() {
        if remember { UserDefaults.standard.set(enabled ? "builtin" : "external",forKey:Self.key) }
        else { UserDefaults.standard.removeObject(forKey:Self.key) }
    }
}

extension App {
    func startProduct() {
        let saved = UserDefaults.standard.string(forKey:Product.key)
        if saved == "external" || saved == "builtin" {
            product.remember = true
            product.enabled = saved == "builtin"
        } else {
            let source = popup(sourceNames,0,tr("Proxy source","代理来源"))
            let remember = NSButton(checkboxWithTitle:tr("Remember my choice","记住选择"),target:nil,action:nil)
            guard dialog(tr("Choose a proxy source","选择代理来源"),
                         tr("Only an explicit connection or a built-in launch starts Xray.",
                            "只有主动连接或启动内置绑定应用才会运行 Xray。"),[source,remember]) == 0 else {
                NSApp.terminate(nil)
                return
            }
            product.enabled = source.indexOfSelectedItem == 1
            product.remember = remember.state == .on
            product.persistChoice()
        }
        if FileManager.default.fileExists(atPath:Settings.file.path) {
            do { product.saved = try Settings.read(Settings.file); product.hadFile = true }
            catch { product.damaged = true }
        }
        show()
    }

    var sourceNames: [String] { [tr("External proxy","不用内置代理"),tr("Built-in proxy","使用内置代理")] }
    var modes: [String] { [tr("Environment","环境变量"),"Chromium",tr("Combined","两者结合")] }
    func productMenu(_ menu: NSMenu) {}
    func restoreNetwork() {}
    func impactText() -> String {
        product.active = product.active.filter { NSRunningApplication(processIdentifier:$0.key)?.isTerminated == false }
        return tr("Apps using this port may lose connectivity. Known launches:\n",
                  "使用该端口的应用可能断网。已知启动的应用：\n") +
            (product.active.isEmpty ? "—" : product.active.values.sorted().joined(separator:", "))
    }

    func productControls(_ stack: NSStackView) {
        let source = popup(sourceNames,product.enabled ? 1 : 0,tr("Source","来源"))
        source.target = self
        source.action = #selector(sourceChanged(_:))
        let remember = NSButton(checkboxWithTitle:tr("Remember choice","记住选择"),
                                target:self,action:#selector(memoryChanged(_:)))
        remember.state = product.remember ? .on : .off
        stack.addArrangedSubview(row(source,remember,button(tr("Import v1…","导入旧版…"),#selector(importLegacy))))
        if product.damaged {
            stack.addArrangedSubview(label(tr("Unreadable settings. Writes and launches blocked.","配置损坏。已禁止写入和启动。")))
            stack.addArrangedSubview(button(tr("Back up and reset…","备份并重置…"),#selector(repair)))
            return
        }
        let apps = product.saved.apps
        let profiles = product.saved.profiles
        stack.addArrangedSubview(label(tr("Applications","应用"),title:true))
        let app = popup(apps.isEmpty ? [tr("Add a .app first","请先添加应用")] : apps.map { entry in
            let route = entry.internalRoute ? tr("Built-in","内置") :
                profiles.first { $0.id == entry.profileId }?.name ?? "?"
            return "\(entry.name)   ·   \(route)"
        },product.app,tr("Application","应用"))
        app.target = self
        app.action = #selector(appChanged(_:))
        stack.addArrangedSubview(row(app,button(tr("Launch","启动"),#selector(launchSelected),primary:true),
                                     button("+",#selector(addApp)),button(tr("Edit","编辑"),#selector(editApp)),
                                     button("−",#selector(removeApp))))
        stack.addArrangedSubview(label(tr("External proxies","外部代理"),title:true))
        let proxy = popup(profiles.isEmpty ? ["—"] : profiles.map { "\($0.name) · \($0.scheme.rawValue) · \($0.port)" },
                          product.profile,tr("Endpoint","端点"))
        proxy.target = self
        proxy.action = #selector(profileChanged(_:))
        stack.addArrangedSubview(row(proxy,button(tr("TCP test","测试 TCP"),#selector(testExternal)),
                                     button("+",#selector(addProfile)),button(tr("Edit","编辑"),#selector(editProfile)),
                                     button("−",#selector(removeProfile))))
    }
    @objc func appChanged(_ sender: NSPopUpButton) { product.app = sender.indexOfSelectedItem }
    @objc func profileChanged(_ sender: NSPopUpButton) { product.profile = sender.indexOfSelectedItem }
    @objc func memoryChanged(_ sender: NSButton) {
        product.remember = sender.state == .on
        product.persistChoice()
    }
    @objc func sourceChanged(_ sender: NSPopUpButton) {
        guard !busy else { refresh(); return }
        let enabled = sender.indexOfSelectedItem == 1
        if !enabled && session != nil {
            guard confirmImpact() else { refresh(); return }
            disconnect()
        }
        product.enabled = enabled
        product.persistChoice()
        if !enabled { nodes.removeAll(); selected = nil }
        record(tr("Source changed. Bindings unchanged.","来源已切换，应用绑定保持不变。"))
    }

    // Changes made while the window is open must never redirect an older selection.
    func ensureFresh() -> Bool {
        let exists = FileManager.default.fileExists(atPath:Settings.file.path)
        if !exists && !product.hadFile { return true }
        do {
            let latest = exists ? try Settings.read(Settings.file) : Settings()
            if latest == product.saved && product.hadFile == exists { return true }
            product.saved = latest
            product.hadFile = exists
            product.app = 0
            product.profile = 0
            record(tr("Settings changed. Review the selection and retry.","配置已变更，请重新核对选择后重试。"))
        } catch {
            product.damaged = true
            refresh()
        }
        return false
    }

    @discardableResult
    func save(_ state: Settings) -> Bool {
        guard !product.damaged, !busy, ensureFresh() else { return false }
        do {
            try state.save()
            product.saved = state
            product.hadFile = true
            product.profile = min(max(0,product.profile),max(0,state.profiles.count-1))
            product.app = min(max(0,product.app),max(0,state.apps.count-1))
            refresh()
            return true
        } catch {
            notice(tr("Check names, paths, ports, bypass rules and file access.",
                      "请检查名称、路径、端口、绕过规则及文件权限。"))
            return false
        }
    }

    @objc func repair() {
        guard product.damaged, !busy, dialog(tr("Back up the damaged file and reset?","备份损坏配置并重置？")) == 0 else { return }
        do {
            try FileManager.default.moveItem(at:Settings.file,to:Settings.file.deletingLastPathComponent()
                .appendingPathComponent("state.damaged-\(UUID().uuidString).json"))
            product.damaged = false
            product.hadFile = false
            save(Settings())
        } catch { notice(tr("Backup failed. Original kept.","备份失败，已保留原文件。")) }
    }

    @objc func importLegacy() {
        guard !busy, !product.damaged else { return }
        let picker = NSOpenPanel()
        picker.allowedContentTypes = [.json]
        guard picker.runModal() == .OK, let file = picker.url,
              file.resolvingSymlinksInPath() != Settings.file.resolvingSymlinksInPath(),
              dialog(tr("Copy v1 and replace test settings?","复制旧版并替换测试版配置？"),
                     tr("Original unchanged. All imported bindings are external.",
                        "保留原文件。所有导入的绑定均按外部代理处理。")) == 0 else { return }
        do { save(try Settings.read(file,legacy:true)) }
        catch { notice(tr("Invalid v1 data, duplicate ID or missing binding. Import cancelled.",
                          "旧配置无效、ID 重复或绑定缺失。已取消导入。")) }
    }

    func bypass(_ value: String) -> [String] {
        value.isEmpty ? [] : value.components(separatedBy:",").map { $0.trimmingCharacters(in:.whitespaces) }
    }

    @objc func addProfile() { profileEditor(nil) }
    @objc func editProfile() {
        if product.saved.profiles.indices.contains(product.profile) { profileEditor(product.profile) }
    }
    func profileEditor(_ index: Int?) {
        guard !busy else { return }
        var state = product.saved
        var value = index.map { state.profiles[$0] } ?? Endpoint()
        let name = input(value.name,tr("Name","名称"))
        let host = input(value.host,tr("Host","地址"))
        let port = input(String(value.port),tr("Port","端口"))
        let scheme = popup(["HTTP","SOCKS5"],value.scheme == .http ? 0 : 1,tr("Type","类型"))
        let rules = input(value.bypass.joined(separator:","),tr("Bypass","绕过列表"))
        guard dialog(tr("External proxy","外部代理"),tr("No credentials. Separate bypass entries with commas.",
          "不可填写凭据。绕过规则用逗号分隔。"),[name,scheme,host,port,label(tr("Bypass","绕过列表")),rules]) == 0 else { return }
        value.name = name.stringValue
        value.host = host.stringValue.trimmingCharacters(in:.whitespacesAndNewlines)
        value.port = UInt32(port.stringValue) ?? 0
        value.scheme = scheme.indexOfSelectedItem == 0 ? .http : .socks5
        value.bypass = bypass(rules.stringValue)
        if let index { state.profiles[index] = value } else { state.profiles.append(value) }
        if save(state) { product.profile = index ?? state.profiles.count-1; refresh() }
    }

    @objc func removeProfile() {
        var state = product.saved
        guard !busy, state.profiles.indices.contains(product.profile) else { return }
        let id = state.profiles[product.profile].id
        guard state.profiles.count > 1, !state.apps.contains(where:{ !$0.internalRoute && $0.profileId == id }) else {
            notice(tr("Keep one external proxy. Rebind applications before deleting.","至少保留一个外部代理，删除前请先改绑应用。"))
            return
        }
        guard dialog(tr("Remove this proxy?","删除该代理？")) == 0 else { return }
        state.profiles.remove(at:product.profile)
        save(state)
    }

    @objc func addApp() { appEditor(nil) }
    @objc func editApp() {
        if product.saved.apps.indices.contains(product.app) { appEditor(product.app) }
    }
    func appEditor(_ index: Int?, externalOnly: Bool = false) {
        guard !busy else { return }
        var state = product.saved
        let existing = index.map { state.apps[$0] }
        var file = existing?.appPath ?? ""
        if existing == nil {
            let picker = NSOpenPanel()
            picker.allowedContentTypes = [.applicationBundle]
            picker.directoryURL = URL(fileURLWithPath:"/Applications")
            guard picker.runModal() == .OK, let path = picker.url?.path else { return }
            file = path
        }
        let name = input(existing?.name ?? URL(fileURLWithPath:file).deletingPathExtension().lastPathComponent,tr("Name","名称"))
        let path = input(file,tr("Application path","应用路径"))
        let mode = popup(modes,existing?.mode.index ?? 0,tr("Launch mode","启动方式"))
        let external = state.profiles.map { $0.name + " · " + $0.host + ":" + String($0.port) }
        let choices = externalOnly ? external : external + [tr("Built-in HTTP","内置 HTTP")]
        guard !choices.isEmpty else { notice(tr("Add an external endpoint first.","请先添加外部代理。")); return }
        let old = state.profiles.firstIndex { $0.id == existing?.profileId } ?? 0
        let start = !externalOnly && existing?.internalRoute == true ? external.count : old
        let binding = popup(choices,start,tr("Binding","绑定"))
        let rules = input((existing?.localBypass ?? Endpoint().bypass).joined(separator:","),tr("Built-in bypass","内置绕过规则"))
        guard dialog(tr("Application","应用"),tr("Changes take effect on next launch.","重启目标应用后生效。"),
                     [name,path,label(tr("Binding","代理绑定")),binding,label(tr("Launch mode","启动方式")),mode,
                      label(tr("Built-in bypass","内置绕过规则")),rules]) == 0 else { return }
        let i = binding.indexOfSelectedItem
        guard choices.indices.contains(i),Mode.allCases.indices.contains(mode.indexOfSelectedItem) else { return }
        let builtIn = i == external.count
        var entry = Entry(name:name.stringValue,appPath:path.stringValue,
                          profileId:builtIn ? "" : state.profiles[i].id, mode:Mode.allCases[mode.indexOfSelectedItem],
                          builtIn:builtIn,localBypass:builtIn ? bypass(rules.stringValue) : nil)
        guard entry.appPath.hasPrefix("/"), entry.appPath.hasSuffix(".app"), !entry.appPath.utf8.contains(0),
              Bundle(url:URL(fileURLWithPath:entry.appPath).resolvingSymlinksInPath())?.bundleIdentifier != nil else {
            notice(tr("Select a valid application bundle.","请选择有效的应用程序包。")); return
        }
        if let index { entry.id = state.apps[index].id; state.apps[index] = entry } else { state.apps.append(entry) }
        if save(state) { product.app = index ?? state.apps.count-1; refresh() }
    }

    @objc func removeApp() {
        var state = product.saved
        guard !busy, state.apps.indices.contains(product.app),
              dialog(tr("Remove the binding? The application stays installed.","删除绑定？不会卸载应用。")) == 0 else { return }
        state.apps.remove(at:product.app)
        save(state)
    }
}
