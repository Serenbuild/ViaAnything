import Foundation
import CryptoKit
import Darwin

final class Lease: CoreSession {
    let connection: Connection
    let token = UUID()
    private let process = Process()
    private let commands = Pipe()
    private let replies = Pipe()
    private let exited = DispatchSemaphore(value: 0)

    private static func digest(_ file: URL) throws -> String {
        guard try file.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey]).isRegularFile == true,
              try file.resourceValues(forKeys: [.isSymbolicLinkKey]).isSymbolicLink != true else {
            throw CoreIssue.integrity
        }
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        var hash = SHA256()
        while try autoreleasepool(invoking: { () throws -> Bool in
            guard let chunk = try handle.read(upToCount: 65536), !chunk.isEmpty else { return false }
            hash.update(data: chunk)
            return true
        }) {}
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }

    init(_ target: Connection, onExit: @escaping (UUID) -> Void) throws {
        connection = target
        guard let root = Bundle.main.executableURL?.deletingLastPathComponent() else { throw CoreIssue.integrity }
        let guardURL = root.appendingPathComponent("via-guard")
        let xray = root.appendingPathComponent("xray")
        guard (try? Self.digest(guardURL)) == guardSHA,
              (try? Self.digest(xray)) == "382a6da7ba6f36ae88bc2e44bc72d2cf2d22c5f8d18e5f7473bc8121b214afad"
        else { throw CoreIssue.integrity }
        process.executableURL = guardURL
        process.standardInput = commands
        process.standardOutput = replies
        process.standardError = FileHandle.nullDevice
        process.environment = [:]
        process.terminationHandler = { [token, exited] _ in
            exited.signal()
            DispatchQueue.main.async { onExit(token) }
        }
        try process.run()
        let frame = "\(target.ports.http)\n\(target.ports.socks)\n\(target.node.link)\n"
        do {
            try commands.fileHandleForWriting.write(contentsOf: Data(frame.utf8))
            try readReady()
        } catch {
            stop()
            throw error
        }
    }

    private func readReady() throws {
        let input = replies.fileHandleForReading
        var fd = pollfd(fd: input.fileDescriptor, events: Int16(POLLIN), revents: 0)
        guard poll(&fd, 1, 6500) > 0, let data = try input.read(upToCount: 1) else { throw CoreIssue.failed }
        if data.first == 66 { throw CoreIssue.busy }
        guard data.first == 82, process.isRunning else { throw CoreIssue.failed }
    }

    var running: Bool { process.isRunning }

    func check() -> Bool {
        do {
            try commands.fileHandleForWriting.write(contentsOf: Data([112]))
            try readReady()
            return true
        } catch { return false }
    }

    func stop() {
        try? commands.fileHandleForWriting.close()
        if process.isRunning { _ = exited.wait(timeout: .now() + 4) }
    }

    static let destination = "https://example.com/"
    static func test(_ port: UInt32) -> (Bool, Int) {
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/usr/bin/curl")
        task.arguments = ["-q","--silent","--fail","--head","--max-time","8","--proxy",
                          "http://127.0.0.1:\(port)","--noproxy","","--output","/dev/null",destination]
        task.environment = [:]
        task.standardOutput = FileHandle.nullDevice
        task.standardError = FileHandle.nullDevice
        let start = ProcessInfo.processInfo.systemUptime
        do { try task.run(); task.waitUntilExit() } catch { return (false,0) }
        return (task.terminationStatus == 0, Int((ProcessInfo.processInfo.systemUptime - start) * 1000))
    }
}
