import AppKit

private func tr(_ en: String, _ zh: String) -> String {
    Locale.preferredLanguages.first?.hasPrefix("zh") == true ? zh : en
}

private struct Ports {
    var http: UInt32 = 10809
    var socks: UInt32 = 10808

    static func test() {
        var ports = Ports()
        for bad in ["", "0", "-1", "65536", "10808", "1e3", " 80"] {
            precondition(!ports.apply(bad, "10808"))
            precondition(ports.http == 10809 && ports.socks == 10808)
        }
        precondition(ports.apply("8080", "1080"))
        precondition(ports.http == 8080 && ports.socks == 1080)
    }

    mutating func apply(_ first: String, _ second: String) -> Bool {
        guard let h = UInt32(first), let s = UInt32(second),
              via_ports_valid(h, s) == 1 else { return false }
        http = h
        socks = s
        return true
    }
}

@main
@MainActor
final class App: NSObject, NSApplicationDelegate, NSWindowDelegate {
    private var status: NSStatusItem?
    private var panel: NSWindow?
    private var ports = Ports()
    private weak var http: NSTextField?
    private weak var socks: NSTextField?
    private weak var message: NSTextField?

    static func main() {
        if CommandLine.arguments.dropFirst().first == "--self-test" {
            Ports.test()
            return
        }
        let app = NSApplication.shared
        let delegate = App()
        app.setActivationPolicy(.accessory)
        app.delegate = delegate
        withExtendedLifetime(delegate) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        item.button?.title = "Via Lite"
        item.button?.toolTip = tr("M0 · Offline", "M0 · 未连接")
        let menu = NSMenu()
        menu.addItem(withTitle: tr("Offline · M0 prototype", "未连接 · M0 原型"),
                     action: nil, keyEquivalent: "")
        menu.addItem(.separator())
        menu.addItem(withTitle: tr("Local ports…", "本地端口…"),
                     action: #selector(showPorts), keyEquivalent: ",").target = self
        menu.addItem(withTitle: tr("Quit Via Lite", "退出 Via Lite"),
                     action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        item.menu = menu
        status = item
    }

    @objc private func showPorts() {
        if panel == nil { panel = makeWindow() }
        panel?.makeKeyAndOrderFront(nil)
        NSApp.activate()
    }

    private func makeWindow() -> NSWindow {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 228),
                              styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = tr("Via Lite · Local ports", "Via Lite · 本地端口")
        window.isReleasedWhenClosed = false
        window.delegate = self
        let title = NSTextField(labelWithString: tr("Loopback only", "仅限本机回环"))
        title.font = .systemFont(ofSize: 18, weight: .semibold)
        let note = NSTextField(labelWithString: tr("M0 validates ports without opening listeners.",
                                                   "M0 仅校验端口，不启动监听。"))
        note.textColor = .secondaryLabelColor
        let h = NSTextField(string: String(ports.http))
        let s = NSTextField(string: String(ports.socks))
        http = h
        socks = s
        func row(_ name: String, _ field: NSTextField) -> NSView {
            field.setAccessibilityLabel(name)
            field.widthAnchor.constraint(equalToConstant: 90).isActive = true
            let label = NSTextField(labelWithString: name)
            label.widthAnchor.constraint(equalToConstant: 80).isActive = true
            return NSStackView(views: [label, NSTextField(labelWithString: "127.0.0.1"), field])
        }
        let button = NSButton(title: tr("Apply", "应用"), target: self, action: #selector(apply))
        button.keyEquivalent = "\r"
        button.bezelColor = .systemPink
        let result = NSTextField(labelWithString: "")
        message = result
        let actions = NSStackView(views: [button, result])
        let stack = NSStackView(views: [title, note, row("HTTP", h), row("SOCKS5", s), actions])
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 12
        stack.translatesAutoresizingMaskIntoConstraints = false
        let content = window.contentView!
        content.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: content.leadingAnchor, constant: 24),
            stack.centerYAnchor.constraint(equalTo: content.centerYAnchor)
        ])
        window.initialFirstResponder = h
        window.center()
        return window
    }

    @objc private func apply() {
        guard let http, let socks else { return }
        let valid = ports.apply(http.stringValue, socks.stringValue)
        message?.textColor = valid ? .secondaryLabelColor : .systemRed
        message?.stringValue = valid
            ? tr("Applied for this session.", "已应用于本次会话。")
            : tr("Use two distinct ports from 1–65535.", "请填两个不同的端口，范围 1–65535。")
    }

    func windowWillClose(_ notification: Notification) {
        panel = nil
    }
}
