import Foundation

/// The dictation running now and where it is, since `changedAt`: what a lagged event stream missed.
public struct DictationSnapshot: Sendable, Hashable {
    public var id: String
    public var state: DictationState
    public var changedAt: Date

    public init(id: String, state: DictationState, changedAt: Date) {
        self.id = id
        self.state = state
        self.changedAt = changedAt
    }
}
