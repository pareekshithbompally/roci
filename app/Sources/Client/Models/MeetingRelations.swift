import Foundation

/// What a meeting relates to.
public struct MeetingRelations: Sendable, Hashable {
    public var entities: [Entity]
    public var shared: [SharedMeeting]
    /// Close in meaning, sharing no names.
    public var similar: [MeetingRef]

    public init(
        entities: [Entity],
        shared: [SharedMeeting],
        similar: [MeetingRef]
    ) {
        self.entities = entities
        self.shared = shared
        self.similar = similar
    }
}
