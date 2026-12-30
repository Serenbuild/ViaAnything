import AppKit

// Explicit operator-only exercises for the two test bundles. Synthetic nodes
// use a reserved domain. No subscription or remote test is performed.
extension App {
    static var sample: Connection {
        Connection(node: Node("trojan://fixture@demo.invalid:443?security=tls", name: "test")!,
                   ports: Ports("29809","29808")!)
    }

    static func exercise(_ option: String) {
        let launch: (Connection) throws -> CoreSession = { try Lease($0) { _ in } }
        do {
            switch option {
            case "--window-cycles":
                let app = NSApplication.shared
                let delegate = App()
                app.setActivationPolicy(.accessory)
                app.finishLaunching()
                delegate.exercising = true
                delegate.product.enabled = true
                for _ in 0..<100 {
                    autoreleasepool {
                        delegate.show()
                        delegate.panel?.close()
                        precondition(delegate.panel == nil)
                    }
                }
            case "--core-cycles":
                for _ in 0..<100 {
                    let session = try launch(sample)
                    precondition(session.check())
                    session.stop()
                }
                let conflict = Connection(node: sample.node,ports: Ports("29819","29818")!)
                let taken = try launch(conflict)
                defer { taken.stop() }
                var live = try launch(sample)
                defer { live.stop() }
                for _ in 0..<20 {
                    let result = Transition.change(live,to:conflict,start:launch)
                    guard result.issue == .busy, let restored = result.session,
                          restored.connection == sample, restored.check() else { fatalError("rollback failed") }
                    live = restored
                }
            case "--soak-24", "--soak-168":
                let session = try launch(sample)
                defer { session.stop() }
                let hours = option == "--soak-24" ? 24 : 168
                for _ in 0..<(hours * 60) {
                    Thread.sleep(forTimeInterval:60)
                    precondition(session.check())
                }
            default: preconditionFailure()
            }
            print("exercise complete")
        } catch { fatalError("exercise failed") }
    }
}
