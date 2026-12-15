import Foundation

/// A meeting that hasn't ended, as the menu bar's Upcoming Meetings lists it.
public struct MenuBarMeeting: Sendable, Hashable {
    /// `id@start`: what Record and Join & Record name.
    public var occurrence: String
    public var title: String
    public var start: Date
    public var end: Date
    /// The call's service ("Zoom"); its link makes the meeting joinable.
    public var provider: String?
    /// How many others are invited.
    public var attendees: Int

    public init(
        occurrence: String, title: String, start: Date, end: Date, provider: String? = nil, attendees: Int = 0
    ) {
        self.occurrence = occurrence
        self.title = title
        self.start = start
        self.end = end
        self.provider = provider
        self.attendees = attendees
    }

    /// It has a call link, so Join & Record can open it.
    public var isJoinable: Bool { provider != nil }
}
