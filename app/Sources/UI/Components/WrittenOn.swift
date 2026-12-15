import SwiftUI

/// Rows written on one after another, as a reply's own words show (`RevealFade`): the text goes straight on into them.
/// Their places are held from the start, so nothing moves. Written once, from `since`; nil shows them as they are.
public struct WrittenOn<Line: View>: View {
    private let lines: [String]
    private let since: Date?
    private let line: (String) -> Line
    @State private var isWritten: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld

    /// `line` draws one of `lines`, its words in a `Text`.
    public init(_ lines: [String], since: Date?, @ViewBuilder line: @escaping (String) -> Line) {
        self.lines = lines
        self.since = since
        self.line = line
        _isWritten = State(initialValue: since.map { WrittenPace(lines).end <= Date().timeIntervalSince($0) } ?? true)
    }

    private var isStill: Bool { isWritten || reduceMotion || motionHeld }

    public var body: some View {
        let pace = WrittenPace(lines)
        TimelineView(.animation(paused: isStill)) { timeline in
            let elapsed = isStill ? .infinity : timeline.date.timeIntervalSince(since ?? .distantPast)
            VStack(alignment: .leading, spacing: 0) {
                ForEach(lines.indices, id: \.self) { index in
                    line(lines[index])
                        .textRenderer(RevealFade(ages: pace.ages(of: index, at: elapsed)))
                        .opacity(elapsed >= pace.start(of: index) ? 1 : 0)
                }
            }
        }
        .task {
            guard !isStill, let since else { return }
            try? await Task.sleep(for: .seconds(pace.end - Date().timeIntervalSince(since)))
            if !Task.isCancelled { isWritten = true }
        }
    }
}

/// When each word of some lines shows: a few on each of the reply's beats (`Motion.Reveal`), straight on from line to line.
struct WrittenPace {
    /// Each line's characters, as when each shows, in seconds from the start.
    private let shows: [[Double]]

    init(_ lines: [String]) {
        var word = 0
        shows = lines.map { line in
            var times: [Double] = []
            var wasSpace = false
            for character in line {
                if wasSpace, !character.isWhitespace { word += 1 }
                wasSpace = character.isWhitespace
                times.append(Double(word / Motion.Reveal.writtenWords) * Motion.Reveal.chunkInterval)
            }
            word += 1
            return times
        }
    }

    /// Every word has shown and faded in.
    var end: Double { (shows.joined().max() ?? 0) + Motion.Reveal.fadeDuration }

    func start(of line: Int) -> Double { shows[line].first ?? 0 }

    /// The line's characters' ages at `elapsed`, newest first, below zero before they show; none once all have faded in.
    func ages(of line: Int, at elapsed: Double) -> [Double] {
        guard elapsed < end else { return [] }
        return shows[line].reversed().map { elapsed - $0 }
    }
}

#Preview("Written on") {
    WrittenOn(["Draft the beta invite", "Turn the open items into to-dos"], since: nil) {
        Row($0, systemImage: "arrow.right", size: .compact, lines: 2)
    }
    .frame(width: Layout.sidebarIdeal)
    .padding(Spacing.small)
    .background(Palette.page)
}
