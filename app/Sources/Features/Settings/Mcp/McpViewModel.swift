import Client
import Foundation
import Observation
import UI

/// Settings › MCP Servers: the permission, the limits and the servers. Rust reads and writes `mcp_config.json`, keeps
/// the fields the app doesn't know, reconfigures the servers a change affects and reports any that fail to start.
@Observable @MainActor
public final class McpViewModel {
    public private(set) var settings = McpSettings()
    public let saving = SaveTracker()
    /// A server that needs a program this Mac doesn't have: its guide shows until it starts or is dismissed.
    public var missing: MissingLauncher?

    private let client: any BackendClient
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        await saving.load { settings = try await client.getMcpSettings() }
        follow()
    }

    private func refresh() async {
        if let settings = try? await client.getMcpSettings() { self.settings = settings }
    }

    public func row(_ name: String) -> McpServerRow? { settings.servers.first { $0.name == name } }

    // MARK: Changes

    public func setAllowAllTools(_ on: Bool) async {
        settings.allowAllTools = on
        await change(.setAllowAllTools(on))
    }

    public func setToolTimeout(_ seconds: Int) async {
        settings.toolTimeoutSeconds = seconds
        await change(.setToolTimeout(seconds))
    }

    public func setMaxToolCalls(_ calls: Int) async {
        settings.maxToolCalls = calls
        await change(.setMaxToolCalls(calls))
    }

    public func setMaxOutput(_ chars: Int) async {
        settings.maxOutputChars = chars
        await change(.setMaxOutput(chars))
    }

    public func setActive(_ name: String, on: Bool) async {
        if let i = settings.servers.firstIndex(where: { $0.name == name }) { settings.servers[i].active = on }
        await change(.setActive(name, on: on))
    }

    /// Saves a server from its sheet; returns the sentence to show in the sheet (a save or start failure), or nil.
    public func save(name: String, previous: String?, entry: McpServerEntry, trusted: Bool) async -> String? {
        var update = McpUpdate()
        let ok = await saving.run {
            update = try await client.updateMcp(.saveServer(name: name, previous: previous, entry: entry))
        }
        if ok, row(name)?.trusted != trusted {
            _ = await saving.run { _ = try await client.updateMcp(.setTrusted(name, on: trusted)) }
        }
        await refresh()
        if !ok { return saving.failure }
        showGuide(update)
        return McpWords.failures(update, guided: missing?.server)
    }

    public func delete(_ name: String) async {
        await change(.deleteServer(name))
    }

    // MARK: JSON sheets

    public func serverJson(_ name: String) async -> String {
        (try? await client.getMcpServerJson(name)) ?? ""
    }

    public func configJson() async -> String {
        (try? await client.getMcpConfigJson()) ?? ""
    }

    /// Saves a JSON sheet: `replacing` the server it edits, or nil for pasted servers; `whole` for the whole config.
    /// Returns the sentence for a problem, or nil when it saved.
    public func saveJson(_ text: String, replacing: String?, whole: Bool) async -> String? {
        do {
            let outcome =
                whole
                ? try await client.saveMcpConfigJson(text)
                : try await client.saveMcpServersJson(text, replacing: replacing)
            switch outcome {
            case .problem(let problem): return McpWords.problem(problem)
            case .saved(let update):
                report(update)
                await refresh()
                return nil
            }
        } catch let error as ClientError {
            return error.text
        } catch {
            return error.localizedDescription
        }
    }

    // MARK: Private

    @discardableResult
    private func change(_ change: McpChange) async -> Bool {
        var update = McpUpdate()
        let ok = await saving.run { update = try await client.updateMcp(change) }
        if ok { report(update) }
        await refresh()
        return ok
    }

    /// Servers that failed to start, shown under the header.
    private func report(_ update: McpUpdate) {
        // Try Again was cancelled: nothing to show.
        if Task.isCancelled { return }
        showGuide(update)
        if let failure = McpWords.failures(update, guided: missing?.server) { saving.report(failure) }
    }

    /// Opens the guide for the first server missing its launcher, or closes it.
    private func showGuide(_ update: McpUpdate) {
        missing = update.failures.lazy.compactMap(MissingLauncher.init).first
    }

    private func follow() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                if case .mcpServerUpdated = event { await self?.refresh() }
            }
        }
    }
}

/// A server that didn't start because the program that launches it isn't installed.
public struct MissingLauncher: Identifiable, Hashable {
    public var id: String { server }
    public let server: String
    public let launcher: McpLauncher

    init?(_ failure: McpFailure) {
        guard let launcher = failure.missing else { return nil }
        server = failure.server
        self.launcher = launcher
    }
}

/// The words of MCP Servers (Rust sends statuses, transports, options and problems).
enum McpWords {
    static func status(_ status: McpServerStatus) -> String {
        switch status {
        case .connected: String(localized: "Connected")
        case .connecting: String(localized: "Connecting…")
        case .offline: String(localized: "Offline")
        case .notConnected: String(localized: "Not connected")
        case .off: String(localized: "Off")
        }
    }

    static func tone(_ status: McpServerStatus) -> StatusBadge.Tone {
        switch status {
        case .connected: .success
        case .connecting: .active
        case .offline, .notConnected: .warning
        case .off: .neutral
        }
    }

    /// The row's description: how it is reached, then its flags, joined by " · ".
    static func describe(_ row: McpServerRow, allowAll: Bool) -> String {
        var parts: [String] = []
        let entry = row.entry
        switch entry.transport {
        case .stdio:
            parts.append(([entry.command] + entry.args).joined(separator: " "))
            if !entry.env.isEmpty {
                parts.append(
                    entry.env.count == 1
                        ? String(localized: "1 env var") : String(localized: "\(entry.env.count) env vars"))
            }
        case .http, .sse:
            let kind = entry.transport == .http ? "HTTP" : "SSE"
            parts.append("\(kind) \(row.maskedUrl ?? "")")
            if !entry.headers.isEmpty {
                parts.append(
                    entry.headers.count == 1
                        ? String(localized: "1 header") : String(localized: "\(entry.headers.count) headers"))
            }
        }
        if row.trusted, !allowAll || row.asksFirst { parts.append(String(localized: "Always allowed")) }
        if row.asksFirst, !row.trusted { parts.append(String(localized: "Always asks")) }
        if entry.allowScreenCode { parts.append(String(localized: "Advanced screens")) }
        return parts.joined(separator: " · ")
    }

    /// The failures as "name: why", without the one its guide is showing (`guided`); nil when there are none.
    static func failures(_ update: McpUpdate, guided: String?) -> String? {
        let failures = update.failures.filter { $0.server != guided }
        return failures.isEmpty ? nil : failures.map { "\($0.server): \($0.message)" }.joined(separator: "\n")
    }

    static func timeout(_ seconds: Int) -> String {
        switch seconds {
        case 60: String(localized: "1 minute")
        case let s where s > 60 && s % 60 == 0: String(localized: "\(s / 60) minutes")
        default: String(localized: "\(seconds) seconds")
        }
    }

    static func calls(_ n: Int) -> String { n == 1 ? String(localized: "1 call") : String(localized: "\(n) calls") }

    static func output(_ chars: Int) -> String {
        chars == 0 ? String(localized: "No limit") : String(localized: "\(chars.formatted()) characters")
    }

    static func problem(_ problem: McpJsonProblem) -> String {
        switch problem {
        case .invalid(let message): String(localized: "Invalid JSON: \(message)")
        case .notObject: String(localized: "Expected a JSON object of servers.")
        case .unwrapped:
            String(localized: "Wrap the config in its server name: { \"my-server\": { \"command\": … } }")
        case .emptyName: String(localized: "Every server needs a non-empty name.")
        case .entryNotObject(let name): String(localized: "\"\(name)\" must be an object.")
        case .unknownType(let name, let kind):
            String(localized: "\"\(name)\" has unknown type \"\(kind)\" (use stdio, http, or sse).")
        case .serversNotObject: String(localized: "\"mcpServers\" must be an object.")
        }
    }
}
