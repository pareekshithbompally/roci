#if os(macOS)
    import Client
    import Foundation

    extension AppIdentity {
        /// `~/Library/Application Support/<bundle id>`.
        public var appData: URL {
            FileManager.default.homeDirectoryForCurrentUser
                .appending(path: "Library/Application Support", directoryHint: .isDirectory)
                .appending(path: bundleId, directoryHint: .isDirectory)
        }
    }
#endif
