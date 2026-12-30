import AppKit

func tr(_ en: String, _ zh: String) -> String {
    let choice = UserDefaults.standard.string(forKey: "displayLanguage")
    return (choice ?? Locale.preferredLanguages.first ?? "en").hasPrefix("zh") ? zh : en
}

@MainActor
func label(_ s: String, title: Bool = false) -> NSTextField {
    let view = NSTextField(labelWithString: s)
    view.font = title ? .systemFont(ofSize: 17, weight: .semibold) : .systemFont(ofSize: 12)
    view.textColor = title ? .labelColor : .secondaryLabelColor
    view.lineBreakMode = .byTruncatingTail
    return view
}

@MainActor
func row(_ views: NSView...) -> NSStackView {
    let stack = NSStackView(views: views)
    stack.spacing = 8
    return stack
}

@MainActor
func input(_ value: String, _ name: String, secure: Bool = false) -> NSTextField {
    let field: NSTextField = secure ? NSSecureTextField() : NSTextField()
    field.placeholderString = name
    field.setAccessibilityLabel(name)
    field.stringValue = value
    field.widthAnchor.constraint(equalToConstant: 350).isActive = true
    return field
}

@MainActor
func popup(_ titles: [String], _ index: Int, _ name: String) -> NSPopUpButton {
    let menu = NSPopUpButton(frame: .zero, pullsDown: false)
    menu.autoenablesItems = false
    for title in titles {
        menu.menu?.addItem(NSMenuItem(title: title, action: nil, keyEquivalent: ""))
    }
    menu.selectItem(at: index)
    menu.setAccessibilityLabel(name)
    menu.widthAnchor.constraint(lessThanOrEqualToConstant: 350).isActive = true
    return menu
}

@MainActor
func dialog(_ title: String, _ detail: String = "", _ views: [NSView] = [],
            buttons: [String] = [tr("Continue","继续"),tr("Cancel","取消")]) -> Int {
    let alert = NSAlert()
    alert.messageText = title
    alert.informativeText = detail
    for text in buttons { alert.addButton(withTitle: text) }
    if !views.isEmpty {
        let stack = NSStackView(views: views)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 6
        stack.frame = NSRect(origin: .zero, size: NSSize(width: 360, height: stack.fittingSize.height + 4))
        alert.accessoryView = stack
        alert.window.initialFirstResponder = views.first { $0 is NSTextField && ($0 as? NSTextField)?.isEditable == true }
    }
    return alert.runModal().rawValue - NSApplication.ModalResponse.alertFirstButtonReturn.rawValue
}

@MainActor
func notice(_ text: String) {
    _ = dialog(text, buttons: [tr("OK","好")])
}

extension App {
    func button(_ title: String, _ action: Selector, primary: Bool = false) -> NSButton {
        let b = NSButton(title: title, target: self, action: action)
        if primary { b.bezelColor = .systemPink }
        return b
    }

    func installMenu() {
        let bar = NSMenu()
        func submenu(_ name: String) -> NSMenu {
            let root = NSMenuItem()
            bar.addItem(root)
            let menu = NSMenu(title: name)
            root.submenu = menu
            return menu
        }
        let app = submenu(Product.name)
        app.addItem(withTitle: tr("Close","关闭"), action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        app.addItem(withTitle: tr("Quit","退出"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let edit = submenu(tr("Edit","编辑"))
        for (name, selector, key) in [(tr("Cut","剪切"),"cut:","x"),(tr("Copy","复制"),"copy:","c"),
                                     (tr("Paste","粘贴"),"paste:","v"),(tr("Select All","全选"),"selectAll:","a")] {
            edit.addItem(withTitle: name, action: NSSelectorFromString(selector), keyEquivalent: key)
        }
        NSApp.mainMenu = bar
    }

    func updateMenu() {
        if !Product.lite && session == nil && !gate.busy {
            if let status { NSStatusBar.system.removeStatusItem(status) }
            status = nil
            return
        }
        let item = status ?? NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        status = item
        item.button?.title = (session == nil ? "○ " : "● ") + Product.name
        let menu = NSMenu()
        func add(_ title: String, _ action: Selector, _ tag: Int = -1) {
            let entry = menu.addItem(withTitle: title, action: action, keyEquivalent: "")
            entry.target = self
            entry.tag = tag
        }
        add(tr("Open settings","打开设置"), #selector(show))
        add(session == nil ? tr("Connect","连接") : tr("Disconnect","断开"), #selector(toggle))
        if session != nil {
            add(tr("Copy HTTP","复制 HTTP"), #selector(copyPort(_:)), 0)
            add(tr("Copy SOCKS5","复制 SOCKS5"), #selector(copyPort(_:)), 1)
        }
        if !nodes.isEmpty {
            let submenu = NSMenu()
            for (i,node) in nodes.enumerated() {
                let entry = submenu.addItem(withTitle: node.name, action: #selector(quick(_:)), keyEquivalent: "")
                entry.target = self
                entry.tag = i
                entry.state = i == selected ? .on : .off
            }
            menu.addItem(withTitle: tr("Switch node","切换节点"), action: nil, keyEquivalent: "").submenu = submenu
        }
        productMenu(menu)
        menu.addItem(.separator())
        menu.addItem(withTitle: tr("Quit","退出"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        item.menu = menu
    }

    @objc func copyPort(_ sender: NSMenuItem) {
        guard let ports = session?.connection.ports else { return }
        let text = sender.tag == 0 ? "http://127.0.0.1:\(ports.http)" : "socks5://127.0.0.1:\(ports.socks)"
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    @objc func show() {
        if panel == nil {
            let window = NSWindow(contentRect: NSRect(x: 0,y: 0,width: 650,height: 400),
                                  styleMask: [.titled,.closable,.miniaturizable], backing: .buffered, defer: false)
            window.title = Product.name
            window.isReleasedWhenClosed = false
            window.delegate = self
            panel = window
            refresh()
            window.center()
        }
        panel?.makeKeyAndOrderFront(nil)
        NSApp.activate()
    }

    func refresh() {
        updateMenu()
        guard let panel, let content = panel.contentView else { return }
        content.subviews.forEach { $0.removeFromSuperview() }
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 14
        stack.translatesAutoresizingMaskIntoConstraints = false
        productControls(stack)
        if product.enabled {
            let state = gate.busy ? tr("Checking…","检查中…") :
                session == nil ? tr("Stopped","未连接") : tr("Running · HTTP and SOCKS5 verified","运行中 · HTTP 和 SOCKS5 握手通过")
            stack.addArrangedSubview(label(tr("Built-in proxy   ·   ","内置代理   ·   ") + state, title: true))
            let select = popup([tr("Select a node","选择节点")] + nodes.map(\.name), (selected ?? -1)+1, tr("Node","节点"))
            select.widthAnchor.constraint(lessThanOrEqualToConstant: 200).isActive = true
            select.target = self
            select.action = #selector(selectNode(_:))
            stack.addArrangedSubview(row(select,button(tr("Import","导入"),#selector(addNode)),
                                         button(tr("Edit","编辑"),#selector(editNode)),
                                         button(tr("Delete","删除"),#selector(deleteNode)),
                                         button(tr("Subscription…","更新订阅…"),#selector(subscribe))))
            stack.addArrangedSubview(row(button(session == nil ? tr("Connect","连接") : tr("Disconnect","断开"),
                                                 #selector(toggle), primary: true),
                                         button("HTTP \(ports.http) · SOCKS5 \(ports.socks)",#selector(editPorts)),
                                         button(tr("Test via example.com","测试 example.com"),#selector(testNode))))
        }
        let result = NSTextField(wrappingLabelWithString: history.last ?? tr("Ready","就绪"))
        result.widthAnchor.constraint(equalToConstant: 580).isActive = true
        result.textColor = .secondaryLabelColor
        stack.addArrangedSubview(result)
        stack.addArrangedSubview(row(button(tr("Session log","会话日志"),#selector(logView)),
                                     button("中文 / English",#selector(language)),
                                     button(tr("Theme","主题"),#selector(theme))))
        content.addSubview(stack)
        NSLayoutConstraint.activate([stack.leadingAnchor.constraint(equalTo: content.leadingAnchor,constant: 26),
                                     stack.topAnchor.constraint(equalTo: content.topAnchor,constant: 24)])
        panel.setContentSize(NSSize(width: 650, height: max(260,stack.fittingSize.height+52)))
    }

    @objc func language() {
        UserDefaults.standard.set(tr("zh","en"),forKey: "displayLanguage")
        installMenu()
        refresh()
    }
    @objc func theme() {
        let index = dialog(tr("Appearance","外观"), buttons: [tr("System","跟随系统"),tr("Light","浅色"),tr("Dark","深色")])
        guard (0...2).contains(index) else { return }
        UserDefaults.standard.set(index,forKey:"theme")
        applyTheme()
    }
    func applyTheme() {
        switch UserDefaults.standard.integer(forKey:"theme") {
        case 1: NSApp.appearance = NSAppearance(named: .aqua)
        case 2: NSApp.appearance = NSAppearance(named: .darkAqua)
        default: NSApp.appearance = nil
        }
    }
    @objc func logView() {
        let scroll = NSScrollView(frame: NSRect(x:0,y:0,width:500,height:260))
        scroll.hasVerticalScroller = true
        let view = NSTextView(frame: scroll.bounds)
        view.isEditable = false
        view.isVerticallyResizable = true
        view.string = history.reversed().joined(separator:"\n")
        scroll.documentView = view
        let alert = NSAlert()
        alert.messageText = tr("Session log · newest first","会话日志 · 最新在前")
        alert.accessoryView = scroll
        alert.runModal()
    }
}
