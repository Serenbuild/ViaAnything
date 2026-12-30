import Foundation

struct Snapshot: Codable {
    enum Setting: Codable, Equatable {
        case text(String)
        case number(Int)

        init?(_ value: Any) {
            if let s = value as? String, s.utf8.count <= 253, !s.contains("@"), !s.contains("://") { self = .text(s) }
            else if let n = value as? NSNumber { self = .number(n.intValue) }
            else { return nil }
        }
        var raw: Any {
            switch self {
            case .text(let s): return s
            case .number(let i): return i
            }
        }
    }
    let service: String
    let original: [String:Setting]
    let applied: [String:Setting]

    static func test() {
        let old: [String:Any] = ["HTTPEnable":0, "HTTPProxy":"old", "Other":"unchanged"]
        let backup = Snapshot("service",old,Ports("8181","8182")!)!
        var new = backup.apply(to:old)
        for _ in 0..<100 {
            precondition(backup.restore(new).compactMapValues(Setting.init) == old.compactMapValues(Setting.init))
        }
        new["HTTPProxy"] = "manual"
        new["Other"] = "other edit"
        let restored = backup.restore(new)
        precondition(restored["HTTPProxy"] as? String == "manual" && restored["Other"] as? String == "other edit")
        precondition(restored["HTTPPort"] == nil && restored["HTTPEnable"] as? Int == 0)
        precondition(Snapshot("id",["ProxyAutoConfigEnable":1],Ports("80","81")!) == nil)
    }

    init?(_ id: String, _ current: [String:Any], _ ports: Ports) {
        for key in ["ProxyAutoConfigEnable","ProxyAutoDiscoveryEnable"] {
            if (current[key] as? NSNumber)?.boolValue == true { return nil }
        }
        var before: [String:Setting] = [:]
        var after: [String:Setting] = [:]
        for prefix in ["HTTP","HTTPS","SOCKS"] {
            after[prefix+"Enable"] = .number(1)
            after[prefix+"Proxy"] = .text("127.0.0.1")
            after[prefix+"Port"] = .number(Int(prefix == "SOCKS" ? ports.socks : ports.http))
        }
        for key in after.keys {
            if let existing = current[key] {
                guard let value = Setting(existing) else { return nil }
                before[key] = value
            }
        }
        service = id
        original = before
        applied = after
    }

    func apply(to current: [String:Any]) -> [String:Any] {
        current.merging(applied.mapValues(\.raw)) { _, new in new }
    }

    func restore(_ current: [String:Any]) -> [String:Any] {
        var values = current
        for prefix in ["HTTP","HTTPS","SOCKS"] {
            for suffix in ["Enable","Proxy","Port"] {
                let key = prefix + suffix
                guard let now = current[key], let written = applied[key], Setting(now) == written else { continue }
                values[key] = original[key]?.raw
            }
        }
        return values
    }
}
