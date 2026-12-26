#if os(macOS)
    import Client
    import Foundation

    extension BackendSetup {
        /// The same setup on another data folder (its database and logs inside it); unchanged for nil.
        public func usingDataFolder(_ folder: URL?) -> BackendSetup {
            guard let folder else { return self }
            var setup = self
            setup.appData = folder.path
            setup.database = folder.appending(path: URL(filePath: database).lastPathComponent).path
            setup.logs = folder.appending(path: "logs", directoryHint: .isDirectory).path
            return setup
        }
    }
#endif
