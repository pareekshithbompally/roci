import Foundation

/// What a meeting relates to.
public struct MeetingRelations: Sendable, Hashable {
    /// Those in People it is linked to.
    public var entities: [Entity]
    /// The other names it heard.
    public var mentioned: [EntityRef]
    public var shared: [SharedMeeting]
    /// Close in meaning, sharing no names.
    public var similar: [MeetingRef]

    public init(
        entities: [Entity],
        mentioned: [EntityRef] = [],
        shared: [SharedMeeting],
        similar: [MeetingRef]
    ) {
        self.entities = entities
        self.mentioned = mentioned
        self.shared = shared
        self.similar = similar
    }
}
