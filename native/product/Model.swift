import Foundation

enum Mode: String, Codable, CaseIterable {
    case environment, chromium, combined
    var index: Int { Self.allCases.firstIndex(of:self)! }
}

enum Scheme: String, Codable { case http, socks5 }

struct Endpoint: Codable, Equatable {
    var id = UUID().uuidString
    var name = "Local"
    var scheme = Scheme.http
    var host = "127.0.0.1"
    var port: UInt32 = 7890
    var bypass = ["localhost","127.0.0.1","::1"]

    init() {}
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy:CodingKeys.self)
        id = try c.decode(String.self,forKey:.id)
        name = try c.decode(String.self,forKey:.name)
        scheme = try c.decode(Scheme.self,forKey:.scheme)
        host = try c.decode(String.self,forKey:.host)
        port = try c.decode(UInt32.self,forKey:.port)
        bypass = try c.decodeIfPresent([String].self,forKey:.bypass) ?? []
    }

    func valid(path: String = "", mode: Mode = .environment) -> Bool {
        guard validName(id,100), validName(name,70), !host.utf8.contains(0), !path.utf8.contains(0),
              bypass.allSatisfy({ !$0.isEmpty && !$0.contains(",") && !$0.utf8.contains(0) }) else { return false }
        return via_launch_valid(host,port,bypass.joined(separator:","),path,UInt32(mode.index)) == 1
    }

    func plan(for mode: Mode) -> (environment:[String:String], arguments:[String]) {
        let h = host.contains(":") && !host.hasPrefix("[") ? "[\(host)]" : host
        let address = "\(h):\(port)"
        var env: [String:String] = [:]
        var args: [String] = []
        for key in ["HTTP_PROXY","HTTPS_PROXY","ALL_PROXY","NO_PROXY"] {
            let value = key == "NO_PROXY" ? bypass.joined(separator:",") :
                (scheme == .http ? "http://" : "socks5h://") + address
            env[key] = mode == .chromium ? "" : value
            env[key.lowercased()] = env[key]
        }
        if mode != .environment {
            args.append("--proxy-server=\(scheme.rawValue)://\(address)")
            if !bypass.isEmpty { args.append("--proxy-bypass-list=" + bypass.joined(separator:";")) }
        }
        return (env,args)
    }
}

func validName(_ s: String, _ max: Int) -> Bool {
    (1...max).contains(s.trimmingCharacters(in:.whitespacesAndNewlines).count)
        && s.rangeOfCharacter(from:.controlCharacters) == nil && !s.contains("://")
}

struct Entry: Codable, Equatable {
    var id = UUID().uuidString
    var name: String
    var appPath: String
    var profileId: String
    var mode: Mode
    var builtIn: Bool?
    var localBypass: [String]?
    var internalRoute: Bool { builtIn == true }
}

struct Settings: Codable, Equatable {
    var schemaVersion = 2
    var profiles = [Endpoint()]
    var apps: [Entry] = []

    enum Failure: Error { case invalid }

    func endpoint(for app: Entry, port: UInt32) -> Endpoint? {
        if app.internalRoute {
            var value = Endpoint()
            value.port = port
            if let rules = app.localBypass { value.bypass = rules }
            return value
        }
        return profiles.first { $0.id == app.profileId }
    }

    func validate() throws {
        guard schemaVersion == 2, profiles.count <= 512, apps.count <= 1024,
              Set(profiles.map(\.id)).count == profiles.count, Set(apps.map(\.id)).count == apps.count,
              profiles.allSatisfy({ $0.valid() }) else { throw Failure.invalid }
        for entry in apps {
            guard validName(entry.name,70), validName(entry.id,100), !entry.appPath.isEmpty,
                  let proxy = endpoint(for:entry,port:10809), proxy.valid(path:entry.appPath,mode:entry.mode)
            else { throw Failure.invalid }
        }
    }

    static func decode(_ data: Data, legacy: Bool) throws -> Settings {
        guard data.count <= 2_097_152 else { throw Failure.invalid }
        var result = try JSONDecoder().decode(Settings.self,from:data)
        guard result.schemaVersion == (legacy ? 1 : 2) else { throw Failure.invalid }
        if legacy {
            result.schemaVersion = 2
            for i in result.apps.indices {
                result.apps[i].builtIn = false
                result.apps[i].localBypass = nil
            }
        }
        for i in result.profiles.indices {
            result.profiles[i].host = result.profiles[i].host.trimmingCharacters(in:.whitespacesAndNewlines)
        }
        try result.validate()
        return result
    }

    static let file = FileManager.default.urls(for:.applicationSupportDirectory,in:.userDomainMask)[0].appendingPathComponent("dev.serenbuild.viaintegrated.test/state.json")
    static func read(_ url: URL, legacy: Bool = false) throws -> Settings {
        let handle = try FileHandle(forReadingFrom:url)
        defer { try? handle.close() }
        return try decode(handle.read(upToCount:2_097_153) ?? Data(),legacy:legacy)
    }
    func save() throws {
        try validate()
        let data = try JSONEncoder().encode(self)
        guard data.count <= 2_097_152 else { throw Failure.invalid }
        try FileManager.default.createDirectory(at:Self.file.deletingLastPathComponent(),
                                                withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])
        try data.write(to:Self.file,options:.atomic)
    }

    static func tests() {
        var state = Settings()
        var proxy = state.profiles[0]
        proxy.host = "::1"
        proxy.scheme = .socks5
        let both = proxy.plan(for:.combined)
        precondition(both.environment["http_proxy"] == "socks5h://[::1]:7890")
        precondition(both.arguments == ["--proxy-server=socks5://[::1]:7890","--proxy-bypass-list=localhost;127.0.0.1;::1"])
        precondition(proxy.plan(for:.environment).arguments.isEmpty)
        precondition(proxy.plan(for:.chromium).environment.values.allSatisfy(\.isEmpty))
        state.apps = [Entry(name:"Demo",appPath:"/Applications/Demo.app",profileId:proxy.id,mode:.combined,builtIn:true)]
        state.schemaVersion = 1
        func roundTrip() -> Settings? {
            try? decode(JSONEncoder().encode(state),legacy:true)
        }
        precondition(roundTrip()?.apps.first?.internalRoute == false)
        state.schemaVersion = 99
        precondition(roundTrip() == nil)
        state.schemaVersion = 1
        state.profiles.append(proxy)
        precondition(roundTrip() == nil)
        state.profiles.removeLast()
        state.apps.append(state.apps[0])
        precondition(roundTrip() == nil)
        state.apps.removeLast()
        state.profiles.removeAll()
        precondition(roundTrip() == nil)
        precondition((try? decode(Data("broken".utf8),legacy:false)) == nil)
        precondition(!proxy.valid(path:"relative.app"))
        precondition(!proxy.valid(path:"/tmp/Bad\0.app"))
    }
}
