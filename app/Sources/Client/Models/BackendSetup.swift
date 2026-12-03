import Foundation

/// The values the backend starts with. `init(identity:…)` derives them by ADR 0012's rules, so an existing user's
/// data and keys open unchanged.
public struct BackendSetup: Sendable, Hashable {
    public var appData: String
    public var database: String
    public var resources: String
    public var logs: String
    public var downloads: String
    public var llamaServer: String?
    public var keychainService: String
    public var keychainAccount: String
    public var appName: String
    public var appVersion: String
    public var homeDir: String
    public var hexDataDir: String
    public var mcpCommand: String?

    /// `resources`: the folder holding the bundled VAD model. `llamaServer`: the bundled binary. `mcpCommand`: this
    /// app's executable, which coding agents launch with `mcp`.
    public init(identity: AppIdentity, resources: String, llamaServer: String?, mcpCommand: String?) {
        let home = FileManager.default.homeDirectoryForCurrentUser
        let appData = identity.appData
        self.appData = appData.path
        self.database = appData.appending(path: identity.displayName.lowercased() + ".db").path
        self.resources = resources
        self.logs = appData.appending(path: "logs", directoryHint: .isDirectory).path
        self.downloads = home.appending(path: "Downloads", directoryHint: .isDirectory).path
        self.llamaServer = llamaServer
        self.keychainService = identity.displayName + " Safe Storage"
        self.keychainAccount = identity.displayName
        self.appName = identity.displayName
        self.appVersion = identity.version
        self.homeDir = home.path
        self.hexDataDir = home.appending(path: "Library/Application Support", directoryHint: .isDirectory).path
        self.mcpCommand = mcpCommand
    }
}
