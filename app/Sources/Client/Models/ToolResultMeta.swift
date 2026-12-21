import Foundation

/// What a tool's result carries for the app only: citations, an image, a view, the meetings a find returned.
public struct ToolResultMeta: Sendable, Hashable {
    public struct MeetingCitation: Sendable, Hashable {
        public var meetingId: String
        public var meetingTitle: String
        public var meetingAt: Date
        public var excerpt: String
        public var score: Double

        public init(meetingId: String, meetingTitle: String, meetingAt: Date, excerpt: String, score: Double) {
            self.meetingId = meetingId
            self.meetingTitle = meetingTitle
            self.meetingAt = meetingAt
            self.excerpt = excerpt
            self.score = score
        }
    }

    public struct DocumentCitation: Sendable, Hashable {
        public var path: String
        public var name: String
        public var page: Int?
        public var excerpt: String
        public var score: Double

        public init(path: String, name: String, page: Int?, excerpt: String, score: Double) {
            self.path = path
            self.name = name
            self.page = page
            self.excerpt = excerpt
            self.score = score
        }
    }

    public struct FoundMeeting: Sendable, Hashable {
        public var id: String
        public var title: String
        public var date: String
        public var snippet: String?

        public init(id: String, title: String, date: String, snippet: String? = nil) {
            self.id = id
            self.title = title
            self.date = date
            self.snippet = snippet
        }
    }

    /// What kind of file a tool made.
    public enum MediaKind: Sendable, Hashable {
        case image, audio, artifact
    }

    /// A file a tool made, kept in the app's files (its app path is its asset's key).
    public struct Media: Sendable, Hashable {
        public var kind: MediaKind
        /// Its app path (`assets/…`).
        public var path: String
        public var mediaType: String
        /// What it shows or says.
        public var alt: String
        public var durationSeconds: Double?
        /// Its file is gone (Storage's keep period took it) though the chat remains.
        public var removed: Bool

        public init(
            kind: MediaKind, path: String, mediaType: String, alt: String, durationSeconds: Double? = nil,
            removed: Bool = false
        ) {
            self.kind = kind
            self.path = path
            self.mediaType = mediaType
            self.alt = alt
            self.durationSeconds = durationSeconds
            self.removed = removed
        }
    }

    public var toolName: String
    public var executionMs: Int
    public var resultCount: Int?
    public var citations: [MeetingCitation]
    public var documentCitations: [DocumentCitation]
    /// The files it made (an image, audio), shown where it ran.
    public var media: [Media]
    public var view: ResultView?
    /// What it did in an Apple app, shown as a card.
    public var apple: AppleResult?
    /// The write it proposed, shown as a card.
    public var proposal: Proposal?
    public var meetings: [FoundMeeting]
    public var revealedTools: [String]
    /// The call never ran: refused as a repeat or past the turn's call limit (not a failure).
    public var skipped: Bool

    public init(
        toolName: String, executionMs: Int = 0, resultCount: Int? = nil, citations: [MeetingCitation] = [],
        documentCitations: [DocumentCitation] = [], media: [Media] = [], view: ResultView? = nil,
        apple: AppleResult? = nil, proposal: Proposal? = nil,
        meetings: [FoundMeeting] = [], revealedTools: [String] = [], skipped: Bool = false
    ) {
        self.toolName = toolName
        self.executionMs = executionMs
        self.resultCount = resultCount
        self.citations = citations
        self.documentCitations = documentCitations
        self.media = media
        self.view = view
        self.apple = apple
        self.proposal = proposal
        self.meetings = meetings
        self.revealedTools = revealedTools
        self.skipped = skipped
    }
}
