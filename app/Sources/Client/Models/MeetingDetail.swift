import Foundation

public struct MeetingDetail: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var inputSource: String?
    public var phase: MeetingPhase
    /// The step Run goes on with (Transcribe, Summarize, Retry), as Rust decides it; nil when nothing waits.
    public var nextStep: MeetingStep?
    /// Whether its recording can be transcribed again (Rust's rule).
    public var canRetranscribe: Bool
    /// Whether its text is settled: its summary can be written again, and a name in it corrected (Rust's rule).
    public var isTextSettled: Bool
    /// Whether the version its last redo replaced can be brought back (Rust's rule).
    public var canRestore: Bool
    /// The speech model that wrote its transcript.
    public var transcriptModel: ModelRef?
    public var calendarEventId: String?
    /// The calendar event's participants by name or address, when it was recorded from one.
    public var participants: [String]
    /// Those of them who were coming, without the user.
    public var guests: [String]
    /// The names it is told as it is transcribed and summarized.
    public var names: [String]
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
        isTextSettled: Bool = false,
        canRestore: Bool = false,
        transcriptModel: ModelRef? = nil,
        calendarEventId: String? = nil,
        participants: [String] = [],
        guests: [String] = [],
        names: [String] = [],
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
        self.isTextSettled = isTextSettled
        self.canRestore = canRestore
        self.transcriptModel = transcriptModel
        self.calendarEventId = calendarEventId
        self.participants = participants
        self.guests = guests
        self.names = names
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
