import Foundation

/// Which documented link it is (Settings › Integrations › URL actions words each).
public enum UrlActionKind: Sendable, Hashable {
    case record, stop, ask, meeting, show, settings
}

/// One of the app's links for other apps, built by Rust with the app's scheme.
public struct UrlActionLink: Sendable, Hashable, Identifiable {
    public var kind: UrlActionKind
    public var link: String
    public var id: String { link }

    public init(kind: UrlActionKind, link: String) {
        self.kind = kind
        self.link = link
    }
}
