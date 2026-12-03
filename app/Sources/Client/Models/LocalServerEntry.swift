import Foundation

public struct LocalServerEntry: Sendable, Hashable {
    public var server: LocalServer
    public var saved: ModelProvider?

    public init(
        server: LocalServer,
        saved: ModelProvider? = nil
    ) {
        self.server = server
        self.saved = saved
    }
}
