import Bindings
import Client
import Foundation

extension McpSettings {
    init(_ value: Bindings.McpSettings) {
        self.init()
        allowAllTools = value.allowAllTools
        toolTimeoutSeconds = Int(value.toolTimeoutSeconds)
        toolTimeoutOptions = value.toolTimeoutOptions.map(Int.init)
        maxToolCalls = Int(value.maxToolCalls)
        maxToolCallsOptions = value.maxToolCallsOptions.map(Int.init)
        maxOutputChars = Int(value.maxOutputChars)
        maxOutputOptions = value.maxOutputOptions.map(Int.init)
        connectTimeoutOptions = value.connectTimeoutOptions.map(Int.init)
        servers = value.servers.map {
            McpServerRow(
                name: $0.name, entry: McpServerEntry($0.entry), active: $0.active, trusted: $0.trusted,
                asksFirst: $0.asksFirst, maskedUrl: $0.maskedUrl, status: McpServerStatus($0.status),
                icon: $0.icon.flatMap(URL.init(string:)), iconDark: $0.iconDark.flatMap(URL.init(string:)))
        }
    }
}

extension McpServerEntry {
    init(_ value: Bindings.McpServerEntry) {
        self.init()
        transport = McpTransport(value.transport)
        command = value.command
        args = value.args
        env = value.env.map { McpPair(name: $0.name, value: $0.value) }
        url = value.url
        headers = value.headers.map { McpPair(name: $0.name, value: $0.value) }
        timeout = value.timeout.map(Int.init)
        allowScreenCode = value.allowScreenCode
    }

    var bindings: Bindings.McpServerEntry {
        Bindings.McpServerEntry(
            transport: transport.bindings, command: command, args: args,
            env: env.map { Bindings.McpPair(name: $0.name, value: $0.value) }, url: url,
            headers: headers.map { Bindings.McpPair(name: $0.name, value: $0.value) },
            timeout: timeout.map { UInt64(max(0, $0)) }, allowScreenCode: allowScreenCode)
    }
}

extension McpTransport {
    init(_ value: Bindings.McpTransport) {
        switch value {
        case .stdio: self = .stdio
        case .http: self = .http
        case .sse: self = .sse
        }
    }

    var bindings: Bindings.McpTransport {
        switch self {
        case .stdio: .stdio
        case .http: .http
        case .sse: .sse
        }
    }
}

extension McpServerStatus {
    init(_ value: Bindings.McpServerStatus) {
        switch value {
        case .connected: self = .connected
        case .connecting: self = .connecting
        case .offline: self = .offline
        case .notConnected: self = .notConnected
        case .off: self = .off
        }
    }
}

extension McpChange {
    var bindings: Bindings.McpChange {
        switch self {
        case .setAllowAllTools(let on): .setAllowAllTools(on: on)
        case .setToolTimeout(let s): .setToolTimeout(seconds: UInt64(max(0, s)))
        case .setMaxToolCalls(let n): .setMaxToolCalls(calls: UInt64(max(0, n)))
        case .setMaxOutput(let n): .setMaxOutput(chars: UInt64(max(0, n)))
        case .saveServer(let name, let previous, let entry):
            .saveServer(name: name, previous: previous, entry: entry.bindings)
        case .deleteServer(let name): .deleteServer(name: name)
        case .setActive(let name, let on): .setActive(name: name, on: on)
        case .setTrusted(let name, let on): .setTrusted(name: name, on: on)
        }
    }
}

extension McpUpdate {
    init(_ value: Bindings.McpUpdate) {
        self.init(failures: value.failures.map(McpFailure.init))
    }
}

extension McpFailure {
    init(_ value: Bindings.McpFailure) {
        self.init(server: value.server, message: value.message, missing: value.missing.map(McpLauncher.init))
    }
}

extension McpLauncher {
    init(_ value: Bindings.McpLauncher) {
        self.init(tool: value.tool, install: value.install, page: value.page.flatMap(URL.init(string:)))
    }
}

extension McpJsonOutcome {
    init(_ value: Bindings.McpJsonOutcome) {
        switch value {
        case .saved(let update): self = .saved(McpUpdate(update))
        case .problem(let problem): self = .problem(McpJsonProblem(problem))
        }
    }
}

extension McpJsonProblem {
    init(_ value: Bindings.McpJsonProblem) {
        switch value {
        case .invalid(let message): self = .invalid(message: message)
        case .notObject: self = .notObject
        case .unwrapped: self = .unwrapped
        case .emptyName: self = .emptyName
        case .entryNotObject(let name): self = .entryNotObject(name: name)
        case .unknownType(let name, let kind): self = .unknownType(name: name, kind: kind)
        case .serversNotObject: self = .serversNotObject
        }
    }
}
