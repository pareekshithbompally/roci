#if os(macOS)
    import Client
    import Foundation

    /// The values the backend starts with.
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
        /// The app's link scheme, which a pairing code opens it with.
        public var urlScheme: String

        /// `resources`: the folder holding the bundled VAD model.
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
            self.urlScheme = identity.urlScheme
        }
    }
#endif
