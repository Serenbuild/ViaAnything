import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif

struct Ports: Equatable {
    let http: UInt32
    let socks: UInt32
    init?(_ h: String, _ s: String) {
        guard let a = UInt32(h), let b = UInt32(s), via_ports_valid(a,b) == 1 else { return nil }
        http = a
        socks = b
    }
}

struct Node: Equatable {
    let link: String
    var name: String
    init?(_ link: String, name: String) {
        guard link.utf8.count <= 8192, !link.utf8.contains(0), via_link_valid(link) == 1 else { return nil }
        self.link = link
        self.name = name
    }

    static func subscription(_ data: Data) -> [Node]? {
        let start = ProcessInfo.processInfo.systemUptime
        guard data.count <= 524288, var text = String(data: data, encoding: .utf8) else { return nil }
        if !text.contains("://") {
            let encoded = text.components(separatedBy: .newlines).joined()
            guard let raw = Data(base64Encoded: encoded),
                  let plain = String(data: raw, encoding: .utf8) else { return nil }
            text = plain
        }
        var result: [Node] = []
        for line in text.split(whereSeparator: \.isNewline) {
            guard result.count < 256, ProcessInfo.processInfo.systemUptime - start < 1,
                  let node = Node(String(line), name: "#\(result.count + 1)") else { return nil }
            result.append(node)
        }
        return result.isEmpty ? nil : result
    }
}

// One ephemeral request. No redirect, cookie jar, credential cache or disk cache.
final class Subscription: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private var body = Data()
    private let done: ([Node]?) -> Void
    init(_ done: @escaping ([Node]?) -> Void) { self.done = done }

    func fetch(_ value: String) {
        guard value.utf8.count <= 4096, let url = URL(string: value),
              url.scheme == "https", url.host != nil, url.user == nil, url.password == nil else {
            done(nil)
            return
        }
        let config = URLSessionConfiguration.ephemeral
        config.urlCache = nil
        config.httpCookieStorage = nil
        config.urlCredentialStorage = nil
        config.timeoutIntervalForRequest = 10
        config.timeoutIntervalForResource = 15
        let session = URLSession(configuration: config, delegate: self, delegateQueue: nil)
        session.dataTask(with: url).resume()
        session.finishTasksAndInvalidate()
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard data.count <= 524288 - body.count else { dataTask.cancel(); return }
        body.append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        let ok = error == nil && (task.response as? HTTPURLResponse)?.statusCode == 200
        let nodes = ok ? Node.subscription(body) : nil
        DispatchQueue.main.async { self.done(nodes) }
    }
}

struct Connection: Equatable {
    let node: Node
    let ports: Ports
}

enum CoreIssue: Error { case integrity, busy, failed }

protocol CoreSession: AnyObject {
    var connection: Connection { get }
    func check() -> Bool
    func stop()
}

struct Transition {
    let session: CoreSession?
    let issue: CoreIssue?

    // Run on the serial connection queue. Only a requested start can retry the old node.
    static func change(_ current: CoreSession?, to next: Connection,
                       start: (Connection) throws -> CoreSession) -> Transition {
        if let current, current.connection == next {
            if current.check() { return Transition(session: current, issue: nil) }
            current.stop()
            return Transition(session: nil, issue: .failed)
        }
        current?.stop()
        do {
            return Transition(session: try start(next), issue: nil)
        } catch {
            let previous = current.flatMap { try? start($0.connection) }
            return Transition(session: previous, issue: error as? CoreIssue ?? .failed)
        }
    }
}

struct Gate {
    private var waiting: [(Bool) -> Void] = []
    var busy: Bool { !waiting.isEmpty }
    mutating func join(_ completion: @escaping (Bool) -> Void) -> Bool {
        waiting.append(completion)
        return waiting.count == 1
    }
    mutating func drain() -> [(Bool) -> Void] {
        defer { waiting.removeAll() }
        return waiting
    }
}

func sessionTests() {
    let link = "trojan://fixture@demo.invalid:443?security=tls"
    let node = Node(link, name: "test")!
    let ports = Ports("10809","10808")!
    let first = Connection(node: node, ports: ports)
    let other = Connection(node: node, ports: Ports("10807","10808")!)
    precondition(Ports("0","1") == nil && Ports("2","2") == nil)
    precondition(Node(link+"\0ignored", name: "test") == nil)
    precondition(Node.subscription(Data((link+"\nbad").utf8)) == nil)
    precondition(Node.subscription(Data(link.utf8).base64EncodedData())?.count == 1)
    precondition(Node.subscription(Data(repeating: 65,count: 524289)) == nil)
    final class Mock: CoreSession {
        let connection: Connection
        var running = true
        init(_ c: Connection) { connection = c }
        func check() -> Bool { running }
        func stop() { running = false }
    }
    for _ in 0..<100 {
        var gate = Gate()
        var calls = 0
        precondition(gate.join { if $0 { calls += 1 } })
        precondition(!gate.join { if $0 { calls += 1 } })
        let result = Transition.change(nil, to: first, start: Mock.init)
        gate.drain().forEach { $0(result.session != nil) }
        precondition(calls == 2 && !gate.busy)
        let reused = Transition.change(result.session, to: first) { _ in fatalError() }
        reused.session?.stop()
        precondition(result.session?.check() == false)
    }
    for _ in 0..<20 {
        let restored = Transition.change(Mock(first), to: other) { c in
            if c == other { throw CoreIssue.busy }
            return Mock(c)
        }
        precondition(restored.issue == .busy && restored.session?.connection == first)
        let lost = Transition.change(restored.session, to: other) { _ in throw CoreIssue.failed }
        precondition(lost.issue != nil && lost.session == nil)
    }
}
