import AppKit

private func tr(_ en: String, _ zh: String) -> String {
    Locale.preferredLanguages.first?.hasPrefix("zh") == true ? zh : en
}

private struct Choice {
    static let suite = "io.serenbuild.ViaAnything.Integrated.M0"
    static let key = "rememberedProxySource"
    var enabled = false
    var remember = false
    var confirmed = false

    static func test() {
        for invalid in [nil, "", "future"] as [String?] {
            let initial = Choice(saved: invalid)
            precondition(!initial.enabled && !initial.remember && !initial.confirmed)
        }
        var current = Choice(saved: "builtin")
        precondition(current.confirmed && current.enabled && current.remember)
        precondition(current.step(builtIn: false) == UInt32(VIA_CHECK_EXTERNAL))
        precondition(current.step(builtIn: true) == UInt32(VIA_SELECT_NODE))
        current.enabled = false
        precondition(current.saved == "external")
        precondition(current.step(builtIn: true) == UInt32(VIA_ASK_ENABLE))
        current.remember = false
        precondition(current.saved == nil && !Choice(saved: current.saved).confirmed)
    }

    init(saved: String?) {
        guard saved == "external" || saved == "builtin" else { return }
        enabled = saved == "builtin"
        remember = true
        confirmed = true
    }

    var saved: String? { remember && confirmed ? (enabled ? "builtin" : "external") : nil }

    func step(builtIn: Bool) -> UInt32 {
        // No node store, runtime or connection in the M0 process.
        via_launch_step(enabled ? 1 : 0, builtIn ? 1 : 0, 0)
    }
}

@main
@MainActor
final class App: NSObject, NSApplicationDelegate {
    private let preferences = UserDefaults(suiteName: Choice.suite)!
    private var choice = Choice(saved: nil)
    private var window: NSWindow?
    private weak var message: NSTextField?

    static func main() {
        if CommandLine.arguments.dropFirst().first == "--self-test" {
            Choice.test()
            return
        }
        let app = NSApplication.shared
        let delegate = App()
        app.setActivationPolicy(.regular)
        app.delegate = delegate
        withExtendedLifetime(delegate) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        choice = Choice(saved: preferences.string(forKey: Choice.key))
        let menu = NSMenu()
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: tr("Close", "关闭"), action: #selector(NSWindow.performClose(_:)),
                        keyEquivalent: "w")
        appMenu.addItem(withTitle: tr("Quit ViaAnything", "退出 ViaAnything"),
                        action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let root = NSMenuItem()
        menu.addItem(root)
        root.submenu = appMenu
        NSApp.mainMenu = menu
        let panel = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 484, height: 316),
                             styleMask: [.titled, .closable, .miniaturizable],
                             backing: .buffered, defer: false)
        panel.title = "ViaAnything · M0"
        panel.isReleasedWhenClosed = false
        window = panel
        render()
        panel.center()
        panel.makeKeyAndOrderFront(nil)
        NSApp.activate()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    private func render() {
        guard let content = window?.contentView else { return }
        content.subviews.forEach { $0.removeFromSuperview() }
        let heading = NSTextField(labelWithString: choice.confirmed
            ? tr("Proxy source", "代理来源") : tr("Choose a proxy source", "选择代理来源"))
        heading.font = .systemFont(ofSize: 20, weight: .semibold)
        let source = NSSegmentedControl(labels: [tr("External proxy", "不用内置代理"),
                                                  tr("Built-in proxy", "使用内置代理")],
                                        trackingMode: .selectOne, target: self, action: #selector(changeSource(_:)))
        source.selectedSegment = choice.enabled ? 1 : 0
        source.setAccessibilityLabel(heading.stringValue)
        let remember = NSButton(checkboxWithTitle: tr("Remember my choice", "记住选择"),
                                target: self, action: #selector(changeMemory(_:)))
        remember.state = choice.remember ? .on : .off
        let caption = NSTextField(labelWithString: tr("M0 previews launch checks. No network or app is started.",
                                                      "M0 仅预览启动检查，不联网、不启动应用。"))
        caption.textColor = .secondaryLabelColor
        let stack = NSStackView(views: [heading, caption, source, remember])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.translatesAutoresizingMaskIntoConstraints = false
        if choice.confirmed {
            let external = NSButton(title: tr("External binding", "外部绑定"),
                                    target: self, action: #selector(externalPreview))
            let builtIn = NSButton(title: tr("Built-in binding", "内置绑定"),
                                   target: self, action: #selector(builtInPreview))
            stack.addArrangedSubview(NSStackView(views: [external, builtIn]))
            let result = NSTextField(wrappingLabelWithString: tr("Choose a binding to preview its next step.",
                                                                 "选择一种绑定以预览下一步。"))
            result.widthAnchor.constraint(equalToConstant: 420).isActive = true
            stack.addArrangedSubview(result)
            message = result
        } else {
            let button = NSButton(title: tr("Continue", "继续"), target: self, action: #selector(confirm))
            button.keyEquivalent = "\r"
            button.bezelColor = .systemPink
            stack.addArrangedSubview(button)
        }
        content.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 28),
            stack.topAnchor.constraint(equalTo: content.topAnchor, constant: 28)
        ])
        window?.makeFirstResponder(source)
    }

    @objc private func changeSource(_ sender: NSSegmentedControl) {
        choice.enabled = sender.selectedSegment == 1
        message?.stringValue = tr("Bindings unchanged. Choose a binding to preview.", "绑定未变。请选择绑定预览。")
        saveChoice()
    }

    @objc private func changeMemory(_ sender: NSButton) {
        choice.remember = sender.state == .on
        saveChoice()
    }

    @objc private func confirm() {
        choice.confirmed = true
        saveChoice()
        render()
    }

    private func saveChoice() {
        guard choice.confirmed else { return }
        if let saved = choice.saved {
            preferences.set(saved, forKey: Choice.key)
        } else {
            preferences.removeObject(forKey: Choice.key)
        }
    }

    @objc private func externalPreview() { preview(builtIn: false) }
    @objc private func builtInPreview() { preview(builtIn: true) }

    private func preview(builtIn: Bool) {
        switch choice.step(builtIn: builtIn) {
        case UInt32(VIA_CHECK_EXTERNAL):
            message?.stringValue = tr("Check only the bound external endpoint. Stop if unreachable.",
                                      "只检查绑定的外部端点。端口不可达时停止启动。")
        case UInt32(VIA_ASK_ENABLE):
            message?.stringValue = tr("Ask before enabling the built-in proxy or rebinding. Cancel leaves it unchanged.",
                                      "提示启用内置代理、改绑外部代理或取消。确认前不做更改。")
        case UInt32(VIA_SELECT_NODE):
            message?.stringValue = tr("Choose a node first. No node is selected or probed automatically.",
                                      "请先选择节点。不会自动选择或探测节点。")
        default:
            message?.stringValue = tr("Stopped. Review the binding.", "已停止，请检查绑定。")
        }
    }
}
