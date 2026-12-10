import Foundation

/// One topic of a meeting, from `startMs` to the next chapter's start.
public struct Chapter: Sendable, Hashable {
    public var title: String
    /// One line on what it covers.
    public var summary: String
    public var startMs: Int

    public init(title: String, summary: String = "", startMs: Int) {
        self.title = title
        self.summary = summary
        self.startMs = startMs
    }
}
