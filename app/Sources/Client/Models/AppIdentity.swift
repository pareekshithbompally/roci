import Foundation

/// The app's identity values (ADR 0012, ADR 0019), read from its bundle. Everything that names the app on disk, in
/// the Keychain or on screen derives from these.
public struct AppIdentity: Sendable, Hashable {
    public var bundleId: String
    public var displayName: String
    public var urlScheme: String
    public var version: String

    public init(bundleId: String, displayName: String, urlScheme: String, version: String) {
        self.bundleId = bundleId
        self.displayName = displayName
        self.urlScheme = urlScheme
        self.version = version
    }

    /// The running app's identity; nil when the bundle lacks it (a build not made by scripts/build-macos.sh).
    public static func fromBundle(_ bundle: Bundle = .main) -> AppIdentity? {
        guard let bundleId = bundle.bundleIdentifier, !bundleId.isEmpty,
            let name = bundle.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String, !name.isEmpty
        else { return nil }
        let types = bundle.object(forInfoDictionaryKey: "CFBundleURLTypes") as? [[String: Any]]
        let scheme = (types?.first?["CFBundleURLSchemes"] as? [String])?.first ?? name.lowercased()
        let version = bundle.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
        return AppIdentity(bundleId: bundleId, displayName: name, urlScheme: scheme, version: version)
    }

    /// `~/Library/Application Support/<bundle id>`.
    public var appData: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appending(path: "Library/Application Support", directoryHint: .isDirectory)
            .appending(path: bundleId, directoryHint: .isDirectory)
    }
}
