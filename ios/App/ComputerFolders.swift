import Foundation

/// What this iPhone keeps of one Mac's, in folders named by its public key: the one place that knows where.
struct ComputerFolders {
    /// What shows while the Mac can't be reached.
    let saved: URL
    /// The Mac's files, copied here to show them; the system may clear them.
    let files: URL

    private static let savedRoot = URL.applicationSupportDirectory.appending(
        path: "computers", directoryHint: .isDirectory)
    private static let filesRoot = URL.cachesDirectory.appending(path: "computers", directoryHint: .isDirectory)

    init(computer key: String) {
        saved = Self.savedRoot.appending(path: key, directoryHint: .isDirectory)
        files = Self.filesRoot.appending(path: key, directoryHint: .isDirectory)
    }

    func erase() {
        for folder in [saved, files] { try? FileManager.default.removeItem(at: folder) }
    }

    /// Erases what is kept of any Mac but `keys`: a removal the app was stopped in the middle of.
    static func eraseAll(except keys: Set<String>) {
        for root in [savedRoot, filesRoot] {
            let kept = (try? FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)) ?? []
            for folder in kept where !keys.contains(folder.lastPathComponent) {
                try? FileManager.default.removeItem(at: folder)
            }
        }
    }

    /// The folders from when an iPhone had one Mac: what was saved is `key`'s from now on, and the files are copied again.
    static func adoptFirst(for key: String?) {
        let files = FileManager.default
        try? files.removeItem(at: .cachesDirectory.appending(path: "computer", directoryHint: .isDirectory))
        let first = URL.applicationSupportDirectory.appending(path: "saved", directoryHint: .isDirectory)
        guard files.fileExists(atPath: first.path(percentEncoded: false)) else { return }
        if let key {
            try? files.createDirectory(at: savedRoot, withIntermediateDirectories: true)
            try? files.moveItem(at: first, to: ComputerFolders(computer: key).saved)
        }
        // Nobody's, or that Mac has newer ones: they are copies.
        try? files.removeItem(at: first)
    }
}
