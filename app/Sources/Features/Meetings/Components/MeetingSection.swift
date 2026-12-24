import Client
import UI

/// One part of a meeting's page: what heads it there and in the outline rail, from one place.
struct MeetingSection {
    /// Its heading's anchor.
    let id: String
    let title: String

    static let summary = Self(id: "summary", title: MeetingCopy.summary)
    static let chapters = Self(id: "chapters", title: MeetingCopy.chapters)
    static let transcript = Self(id: "transcript", title: MeetingCopy.transcript)

    /// The scroll targets of a chapter in the list and of a turn.
    static func chapter(_ index: Int) -> String { "chapter-\(index)" }
    static func turn(_ index: Int) -> String { "turn-\(index)" }

    /// Every heading on the page: the summary and its parts, Chapters, then the transcript and each chapter in it.
    static func outline(_ summary: MeetingSummary?, turns: [Turn]) -> Outline {
        var headings: [Outline.Heading] = []
        if let summary {
            headings.append(Self.summary.heading())
            // The overview's own top level sits one under Summary, beside its other parts.
            let parts = MarkdownView.outline(of: summary.overview, anchor: Self.summary.id)
            let top = parts.map(\.level).min() ?? 1
            headings += parts.map { .init(id: $0.id, level: $0.level - top + 2, title: $0.title) }
            headings += summary.lists.map { $0.section.heading(level: 2) }
            if !summary.chapters.isEmpty { headings.append(chapters.heading()) }
        }
        if !turns.isEmpty { headings += transcript(turns, chapters: summary?.chapters ?? []) }
        return Outline(headings)
    }

    /// A chapter stands at its first turn, which its title heads, and is current while its turns are read.
    private static func transcript(_ turns: [Turn], chapters: [Chapter]) -> [Outline.Heading] {
        let read = Dictionary(grouping: turns.indices) { index in
            turns[index].chapter.flatMap { chapters.indices.contains($0) ? $0 : nil }
        }
        let body = { (chapter: Int?) in (read[chapter] ?? []).map(turn) }
        return [transcript.heading(body: body(nil))]
            + chapters.enumerated().compactMap { index, chapter in
                let own = body(index)
                // Read past it and no turn starts in it: nothing to go to.
                if own.isEmpty, let last = turns.last?.chapter, last > index { return nil }
                return .init(id: own.first ?? unread(index), level: 2, title: chapter.title, body: own)
            }
    }

    private static let unreadChapter = "unread-chapter-"

    /// A chapter whose turns aren't read yet, and back.
    private static func unread(_ chapter: Int) -> String { "\(unreadChapter)\(chapter)" }
    static func unreadChapter(_ id: String) -> Int? {
        id.hasPrefix(unreadChapter) ? Int(id.dropFirst(unreadChapter.count)) : nil
    }

    private func heading(level: Int = 1, body: [String] = []) -> Outline.Heading {
        .init(id: id, level: level, title: title, body: body)
    }
}

extension MeetingSummary {
    /// Its bulleted parts that hold anything, in the page's order.
    var lists: [(section: MeetingSection, items: [String])] {
        [
            (.init(id: "key-points", title: MeetingCopy.keyPoints), keyPoints),
            (.init(id: "decisions", title: MeetingCopy.decisions), decisions),
            (.init(id: "next-steps", title: MeetingCopy.nextSteps), nextSteps),
            (
                .init(id: "filled-notes", title: MeetingCopy.filledNotes),
                filledNotes.map { "**\($0.note)** — \($0.text)" }
            ),
        ].filter { !$0.items.isEmpty }
    }
}
