import AppKit
import Foundation

// LaunchServices is the supported way to launch a .app with environment and arguments.
// Keep this executable unsandboxed: macOS ignores OpenConfiguration.environment
// when the caller is sandboxed. Data arrives as JSON over stdin, never via shell.
private struct Request: Decodable {
    let path: String
    let environment: [String: String]
    let arguments: [String]
}

// `code` is an ErrorCode from src-tauri/src/error.rs; the app translates it.
private struct Response: Encodable {
    var pid: Int32?
    var code: String?
    var detail: String?
}

private func emit(_ result: Response, exitCode: Int32) -> Never {
    if let data = try? JSONEncoder().encode(result) {
        FileHandle.standardOutput.write(data)
        FileHandle.standardOutput.write(Data([0x0A]))
    }
    exit(exitCode)
}

private let request: Request
do {
    request = try JSONDecoder().decode(Request.self, from: FileHandle.standardInput.readDataToEndOfFile())
} catch {
    emit(Response(code: "helperFailed", detail: error.localizedDescription), exitCode: 2)
}

let url = URL(fileURLWithPath: request.path)
var isDirectory: ObjCBool = false
let exists = FileManager.default.fileExists(atPath: url.path, isDirectory: &isDirectory)
guard exists && isDirectory.boolValue && url.pathExtension.lowercased() == "app" else {
    emit(Response(code: "bundleMissing"), exitCode: 2)
}

guard let bundle = Bundle(url: url), let bundleID = bundle.bundleIdentifier else {
    emit(Response(code: "bundleInvalid"), exitCode: 2)
}

// A running instance can absorb a new launch and silently ignore proxy settings.
if !NSRunningApplication.runningApplications(withBundleIdentifier: bundleID).isEmpty {
    emit(Response(code: "alreadyRunning"), exitCode: 3)
}

let configuration = NSWorkspace.OpenConfiguration()
var environment = request.environment
// LaunchServices inherits omitted keys; empty values prevent stale parent proxy settings.
for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "all_proxy", "no_proxy"] {
    if environment[key] == nil { environment[key] = "" }
}
configuration.environment = environment
configuration.arguments = request.arguments
configuration.activates = true
configuration.createsNewApplicationInstance = true

let semaphore = DispatchSemaphore(value: 0)
var launchedPID: Int32?
var launchError: String?
NSWorkspace.shared.openApplication(at: url, configuration: configuration) { running, error in
    launchedPID = running?.processIdentifier
    launchError = error?.localizedDescription
    semaphore.signal()
}

if semaphore.wait(timeout: .now() + 30) == .timedOut {
    emit(Response(code: "launchTimeout"), exitCode: 4)
}
if let launchError {
    emit(Response(code: "launchRefused", detail: launchError), exitCode: 4)
}
guard let launchedPID else {
    emit(Response(code: "launchRefused", detail: "No running application was returned."), exitCode: 4)
}
emit(Response(pid: launchedPID), exitCode: 0)
