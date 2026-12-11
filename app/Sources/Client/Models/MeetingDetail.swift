import Foundation

public struct MeetingDetail: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var inputSource: String?
    public var phase: MeetingPhase
    /// The step Run goes on with (Transcribe, Summarize, Retry), as Rust decides it; nil when nothing waits.
    public var nextStep: MeetingStep?
    /// Whether Re-transcribe can run (Rust's rule).
    public var canRetranscribe: Bool
    public var calendarEventId: String?
    /// The calendar event's participants by name or address, when it was recorded from one.
    public var participants: [String]
    public var createdAt: Date
    public var updatedAt: Date
    public var categories: [String]
    public var audioRemovedAt: Date?
    /// Why its recording stopped by itself, when it did.
    public var stopReason: StopReason?
    /// The transcript's first turns; the rest: `getMeetingTurns`.
    public var turns: [Turn]
    /// How many turns the transcript has in all.
    public var turnCount: Int
    public var summary: MeetingSummary?
    public var recordings: [Recording]
    public var notes: MeetingNotes

    public init(
        id: String,
        title: String,
        inputSource: String? = nil,
        phase: MeetingPhase,
        nextStep: MeetingStep? = nil,
        canRetranscribe: Bool = false,
        calendarEventId: String? = nil,
        participants: [String] = [],
        createdAt: Date,
        updatedAt: Date,
        categories: [String],
        audioRemovedAt: Date? = nil,
        stopReason: StopReason? = nil,
        turns: [Turn] = [],
        turnCount: Int? = nil,
        summary: MeetingSummary? = nil,
        recordings: [Recording] = [],
        notes: MeetingNotes = MeetingNotes()
    ) {
        self.id = id
        self.title = title
        self.inputSource = inputSource
        self.phase = phase
        self.nextStep = nextStep
        self.canRetranscribe = canRetranscribe
        self.calendarEventId = calendarEventId
        self.participants = participants
        self.createdAt = createdAt
        self.updatedAt = updatedAt
        self.categories = categories
        self.audioRemovedAt = audioRemovedAt
        self.stopReason = stopReason
        self.turns = turns
        self.turnCount = turnCount ?? turns.count
        self.summary = summary
        self.recordings = recordings
        self.notes = notes
    }
}
