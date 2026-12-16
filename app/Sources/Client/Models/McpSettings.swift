import Foundation

/// Settings › MCP Servers as Rust reads `mcp_config.json`: the limits with their options, and every server.
public struct McpSettings: Sendable, Hashable {
    public var allowAllTools = false
    public var toolTimeoutSeconds = 30
    public var toolTimeoutOptions: [Int] = []
    public var maxToolCalls = 10
    public var maxToolCallsOptions: [Int] = []
    /// Characters; 0: no limit.
    public var maxOutputChars = 40_000
    public var maxOutputOptions: [Int] = []
    public var connectTimeoutOptions: [Int] = []
    public var servers: [McpServerRow] = []

    public init() {}
}

/// How a server is reached.
public enum McpTransport: Sendable, Hashable, CaseIterable {
    case stdio, http, sse
}

/// A name and its value: an environment variable, a header.
public struct McpPair: Sendable, Hashable, Identifiable {
    public var id: String { name }
    public var name: String
    public var value: String

    public init(name: String, value: String) {
        self.name = name
        self.value = value
    }
}

/// A server as its form edits it.
public struct McpServerEntry: Sendable, Hashable {
    public var transport: McpTransport = .stdio
    public var command = ""
    public var args: [String] = []
    public var env: [McpPair] = []
    public var url = ""
    public var headers: [McpPair] = []
    /// Seconds; nil: the default.
    public var timeout: Int?
    public var allowScreenCode = false

    public init() {}
}

/// Where a server stands now.
public enum McpServerStatus: Sendable, Hashable {
    case connected, connecting, offline, notConnected, off
}

/// One server as Settings lists it.
public struct McpServerRow: Sendable, Hashable, Identifiable {
    public var id: String { name }
    public var name: String
    public var entry: McpServerEntry
    public var active: Bool
    /// "Always allow".
    public var trusted: Bool
    /// "Run tools without asking" doesn't cover it.
    public var asksFirst: Bool
    /// Its URL with secrets masked (remote servers).
    public var maskedUrl: String?
    public var status: McpServerStatus
    public var icon: URL?
    public var iconDark: URL?

    public init(
        name: String, entry: McpServerEntry = .init(), active: Bool = false, trusted: Bool = false,
        asksFirst: Bool = false, maskedUrl: String? = nil, status: McpServerStatus = .off, icon: URL? = nil,
        iconDark: URL? = nil
    ) {
        self.name = name
        self.entry = entry
        self.active = active
        self.trusted = trusted
        self.asksFirst = asksFirst
        self.maskedUrl = maskedUrl
        self.status = status
        self.icon = icon
        self.iconDark = iconDark
    }
}

/// One change to the MCP config.
public enum McpChange: Sendable, Hashable {
    case setAllowAllTools(Bool)
    case setToolTimeout(Int)
    case setMaxToolCalls(Int)
    case setMaxOutput(Int)
    /// Adds or replaces a server; `previous` renames it from that name.
    case saveServer(name: String, previous: String?, entry: McpServerEntry)
    case deleteServer(String)
    case setActive(String, on: Bool)
    case setTrusted(String, on: Bool)
}

/// Servers that failed to start after a change (saved off).
public struct McpUpdate: Sendable, Hashable {
    public var failures: [McpFailure]

    public init(failures: [McpFailure] = []) {
        self.failures = failures
    }
}

/// Why one server didn't start.
public struct McpFailure: Sendable, Hashable {
    public var server: String
    public var message: String
    /// What to install, when the program that launches it is missing.
    public var missing: McpLauncher?

    public init(server: String, message: String, missing: McpLauncher? = nil) {
        self.server = server
        self.message = message
        self.missing = missing
    }
}

/// A program that launches servers, and how to install it.
public struct McpLauncher: Sendable, Hashable {
    public var tool: String
    /// The Terminal line that installs it, when it has one.
    public var install: String?
    /// Its installation page.
    public var page: URL?

    public init(tool: String, install: String? = nil, page: URL? = nil) {
        self.tool = tool
        self.install = install
        self.page = page
    }
}

/// Why a JSON sheet's text can't be saved.
public enum McpJsonProblem: Sendable, Hashable {
    case invalid(message: String)
    case notObject, unwrapped, emptyName
    case entryNotObject(name: String)
    case unknownType(name: String, kind: String)
    case serversNotObject
}

public enum McpJsonOutcome: Sendable, Hashable {
    case saved(McpUpdate)
    case problem(McpJsonProblem)
}
