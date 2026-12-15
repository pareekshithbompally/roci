import AppKit
import SwiftUI

/// The words being dictated, on one line beside the HUD: each shows whole, where it belongs, and stays there. Words
/// come one at a time at an even pace however unevenly they are heard; a full line rolls up once and the next begins at
/// its start; a word heard better changes in place. The plate never changes size.
struct LiveWords: View {
    let committed: String
    let tentative: String
    @State private var line = LiveWordsLine(room: Self.room)
    @State private var pace = LiveWordsPace()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld

    private static let room = Layout.dictationHUDTextWidth - 2 * Spacing.medium
    private static let height = Layout.dictationHUDTextLine

    private struct Heard: Equatable {
        let committed: String
        let tentative: String
    }

    private var isStill: Bool { reduceMotion || motionHeld }

    var body: some View {
        ZStack(alignment: .topLeading) {
            ForEach(line.drawn) { word in
                LiveWord(word: word, hasLeft: word.line < line.current, isStill: isStill)
                    .offset(y: CGFloat(word.line) * Self.height)
            }
        }
        .frame(width: Self.room, height: Self.height, alignment: .topLeading)
        .animation(isStill ? nil : Motion.Voice.wordRoll) { $0.offset(y: -CGFloat(line.current) * Self.height) }
        .padding(.horizontal, Spacing.medium)
        .padding(.vertical, Spacing.compact)
        .clipShape(.capsule)
        .glassEffect(.regular, in: .capsule)
        .task(id: Heard(committed: committed, tentative: tentative)) { await stream() }
    }

    /// Takes what is heard now, then shows the words still waiting, each when the pace lets it; what is heard next takes
    /// over from there.
    private func stream() async {
        pace.rest(until: .now)
        withAnimation(isStill ? nil : Motion.Voice.wordChange) { line.hear(committed: committed, tentative: tentative) }
        guard !isStill else { return line.showAll() }
        await showWaiting()
        // The newest word may still be going on: it waits for the next one, or for a rest.
        try? await Task.sleep(for: Motion.Voice.wordRest)
        guard !Task.isCancelled else { return }
        pace.rest(until: .now)
        line.endNewest()
        await showWaiting()
    }

    private func showWaiting() async {
        while line.waiting > 0, !Task.isCancelled {
            if pace.isDue(at: .now, waiting: line.waiting) { line.showNext() }
            try? await Task.sleep(for: Motion.Voice.wordFrame)
        }
    }
}

/// One word: it fades in once, where it stands; a better hearing of it cross-fades in the same place.
private struct LiveWord: View {
    let word: LiveWordsLine.Word
    /// Its line has rolled away.
    let hasLeft: Bool
    let isStill: Bool
    @State private var hasCome = false

    var body: some View {
        ZStack(alignment: .leading) {
            Text(verbatim: word.text)
                .id(word.text)
                .transition(.opacity)
        }
        .animation(isStill ? nil : Motion.Voice.wordChange, value: word.text)
        .font(Typography.callout)
        .lineLimit(1)
        .frame(
            width: Layout.dictationHUDTextWidth - 2 * Spacing.medium, height: Layout.dictationHUDTextLine,
            alignment: .leading
        )
        .animation(isStill ? nil : Motion.Voice.wordSettle) {
            $0.foregroundStyle(word.isSettled ? Palette.primaryText : Palette.secondaryText)
        }
        .opacity(hasCome || isStill ? 1 : 0)
        .animation(isStill ? nil : Motion.Voice.wordRoll) { $0.opacity(hasLeft ? 0 : 1) }
        .animation(isStill ? nil : Motion.Voice.wordSlide) { $0.offset(x: word.x) }
        .onAppear { withAnimation(isStill ? nil : Motion.Voice.wordIn) { hasCome = true } }
    }
}

/// Where each dictated word stands. A word gets its line and place when it shows and keeps them; only a better hearing of
/// a word on the current line moves the words after it, by the difference.
struct LiveWordsLine {
    struct Word: Identifiable, Equatable {
        struct ID: Hashable {
            let index: Int
            let line: Int
        }

        /// Where it stands in the dictation, so a better hearing keeps its place.
        let index: Int
        var text: String
        var isSettled: Bool
        var line = 0
        var x: CGFloat = 0

        /// One that outgrows its line fades in on the next, never flies there.
        var id: ID { ID(index: index, line: line) }
    }

    /// A word as heard; `follows` the one before with no space (a piece of a long word, Chinese or Japanese).
    private struct Piece: Equatable {
        var text: String
        var follows: Bool
    }

    private let room: CGFloat
    private let width: (String) -> CGFloat
    private var heard: [Piece] = []
    private var settled = 0
    /// The newest word may still be going on, so it isn't shown yet.
    private var newestIsOpen = false
    private(set) var words: [Word] = []

    init(room: CGFloat, width: @escaping (String) -> CGFloat = Self.measure) {
        self.room = room
        self.width = width
    }

    /// The line showing.
    var current: Int { words.last?.line ?? 0 }
    /// The line showing and the one rolling away above it.
    var drawn: ArraySlice<Word> {
        let first = current - 1
        return words[(words.lastIndex { $0.line < first }.map { $0 + 1 } ?? 0)...]
    }
    /// Whole words heard and not shown yet.
    var waiting: Int { max(heard.count - (newestIsOpen ? 1 : 0) - words.count, 0) }

    /// Takes the dictation as heard now; `tentative` goes straight on from `committed`, mid-word too.
    mutating func hear(committed: String, tentative: String) {
        let text = committed + tentative
        heard = Self.pieces(of: text)
        newestIsOpen = text.last.map { !$0.isWhitespace && !$0.isPunctuation && !$0.isWrittenWithoutSpaces } ?? false
        let firm = Self.pieces(of: committed)
        // The last firm word may still be going on in the tentative text.
        settled = zip(firm, heard).prefix { $0 == $1 }.count
        if words.count > heard.count { words.removeLast(words.count - heard.count) }
        var moved: Int?
        for index in words.indices {
            words[index].isSettled = index < settled
            guard words[index].text != heard[index].text else { continue }
            words[index].text = heard[index].text
            if words[index].line == current, moved == nil { moved = index }
        }
        guard let moved else { return }
        // The line's first word keeps the line.
        for index in words.indices[moved...] where words[index].x > 0 { place(index) }
    }

    mutating func showNext() {
        guard waiting > 0 else { return }
        let index = words.count
        words.append(Word(index: index, text: heard[index].text, isSettled: index < settled))
        place(index)
    }

    /// The newest word has rested: it is whole.
    mutating func endNewest() { newestIsOpen = false }

    mutating func showAll() {
        endNewest()
        while waiting > 0 { showNext() }
    }

    /// After the word before it, or at the start of the next line when it doesn't fit.
    private mutating func place(_ index: Int) {
        guard index > 0 else { return }
        let before = words[index - 1]
        let x = before.x + width(before.text) + (heard[index].follows ? .zero : Spacing.xSmall)
        let fits = x + width(words[index].text) <= room
        words[index].line = fits ? before.line : before.line + 1
        words[index].x = fits ? x : .zero
    }

    /// The longest piece, characters: short enough to fit a line, so a long link or text written without spaces is
    /// never cut.
    private static let longest = 24

    private static func pieces(of text: String) -> [Piece] {
        text.split(whereSeparator: \.isWhitespace).flatMap { word in
            var pieces: [Piece] = []
            var standsAlone = false
            for character in word {
                let isWhole = character.isWrittenWithoutSpaces
                if pieces.isEmpty || isWhole || standsAlone || pieces[pieces.count - 1].text.count == longest {
                    pieces.append(Piece(text: String(character), follows: !pieces.isEmpty))
                } else {
                    pieces[pieces.count - 1].text.append(character)
                }
                standsAlone = isWhole
            }
            return pieces
        }
    }

    /// A word's width as `LiveWord` draws it.
    private static func measure(_ text: String) -> CGFloat {
        let font = NSFont.systemFont(ofSize: Typography.callout.size)
        return NSAttributedString(string: text, attributes: [.font: font, .kern: Typography.tracking]).size().width
    }
}

extension Character {
    /// A Chinese or Japanese character: a line may break at any of them.
    fileprivate var isWrittenWithoutSpaces: Bool {
        unicodeScalars.first.map { $0.properties.isIdeographic || (0x3040...0x30FF).contains($0.value) } ?? false
    }
}

/// When the next word shows: at a rate that follows how many wait, changing smoothly, so a burst of words comes out as a
/// stream (`Motion.Voice.wordRate`).
struct LiveWordsPace {
    private var rate = Motion.Voice.wordRateAtFirst
    /// How much of the next word's wait has passed, 0 to 1.
    private var passed = 0.0
    private var last: ContinuousClock.Instant?

    /// Nothing waited until `now`.
    mutating func rest(until now: ContinuousClock.Instant) {
        guard last != nil else { return }
        advance(to: now, waiting: 0)
    }

    /// Whether a word shows at `now`, `waiting` being how many could.
    mutating func isDue(at now: ContinuousClock.Instant, waiting: Int) -> Bool {
        advance(to: now, waiting: waiting)
        guard passed >= 1 else { return false }
        passed = 0
        return true
    }

    private mutating func advance(to now: ContinuousClock.Instant, waiting: Int) {
        let seconds = last.map { (now - $0) / .seconds(1) } ?? 0
        last = now
        let wanted = Motion.Voice.wordRate(waiting: waiting)
        rate += (wanted - rate) * min(1, seconds / Motion.Voice.wordRateEase)
        passed = min(1, passed + rate * seconds)
    }
}

#Preview("Live words") {
    VStack(alignment: .leading, spacing: Spacing.large) {
        LiveWords(committed: "Ask Priya whether the meter", tentative: " shipment")
        // A full line has rolled away.
        LiveWords(
            committed: "Ask Priya whether the meter shipment can move to Thursday because the warehouse is closed",
            tentative: "")
        LiveWords(committed: "木曜日に出荷できるか確認してください", tentative: "")
    }
    .padding(Spacing.large)
    .background(Palette.page)
    .motionStill(true)
}
