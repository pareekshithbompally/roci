import Foundation

public struct SourceStatus: Sendable, Hashable {
    public var ownerId: String
    public var state: SourceState
    public var error: String?

    public init(
        ownerId: String,
        state: SourceState,
        error: String? = nil
    ) {
        self.ownerId = ownerId
        self.state = state
        self.error = error
    }
}
