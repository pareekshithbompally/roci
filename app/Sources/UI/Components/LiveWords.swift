import SwiftUI

/// The words being dictated, as the HUD and the composer show them: each shows whole, where it belongs, and stays there.
struct LiveWords: View {
    /// How the words are set, and how much of them shows.
    struct Look: Equatable {
        let text: TextStyle
        let lineHeight: CGFloat
        let lineSpacing: CGFloat
        /// The room a line has; zero until it is measured.
        let width: CGFloat
        /// Every line shows, under the one before; otherwise one does, and a full one rolls away.
        let showsAllLines: Bool
        /// As wide as its words; otherwise as wide as its room.
        var hugsWords = false

        /// One line beside the HUD.
        static let hud = Look(
            text: Typography.callout, lineHeight: Layout.dictationHUDTextLine, lineSpacing: .zero,
            width: Layout.dictationHUDTextWidth - 2 * Spacing.medium, showsAllLines: false)

        /// Over the composer, `width` wide, set as its box sets text, so the words land in it as they are.
        static func composer(width: CGFloat) -> Look {
            Look(
                text: Typography.prose, lineHeight: Typography.proseLineHeight,
                lineSpacing: Typography.proseLineSpacing, width: width, showsAllLines: true)
        }

        /// In a bubble as wide as its words, a line at most `room`, set as a sent message is.
        static func bubble(room: CGFloat) -> Look {
            var look = composer(width: room)
            look.hugsWords = true
            return look
        }

        /// From one line's top to the next.
        var pitch: CGFloat { lineHeight + lineSpacing }

        /// How tall `lines` lines are.
        func height(ofLines lines: Int) -> CGFloat { CGFloat(lines - 1) * pitch + lineHeight }

        /// Measures words as `LiveWord` draws them: in the reader's text size, which `systemFont(ofSize:)` ignores.
        @MainActor func makeRuler() -> (String) -> CGFloat {
            let marks: [NSAttributedString.Key: Any] = [.font: text.appKitFont(), .kern: Typography.tracking]
            return { NSAttributedString(string: $0, attributes: marks).size().width }
        }
    }

    private let committed: String
    private let tentative: String
    private let look: Look
    private let settling: Color
    private let given: String
    private let isOver: Bool
    @State private var line: LiveWordsLine
    @State private var pace = LiveWordsPace()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.motionHeld) private var motionHeld

    /// `settling` colours words that may still change; `given`: the start of `committed`, typed before and shown at once;
    /// `isOver` shows every word at once: the speaking has stopped.
    init(
        committed: String, tentative: String, look: Look = .hud, settling: Color = Palette.secondaryText,
        given: String = "", isOver: Bool = false
    ) {
        self.committed = committed
        self.tentative = tentative
        self.look = look
        self.settling = settling
        self.given = given
        self.isOver = isOver
        let ruler = look.makeRuler()
        _line = State(
            initialValue: LiveWordsLine(
                room: look.width, gap: look.showsAllLines ? ruler(" ") : Spacing.xSmall,
                showsAllLines: look.showsAllLines, width: ruler))
    }

    private struct Heard: Equatable {
        let committed: String
        let tentative: String
        let width: CGFloat
        let isOver: Bool
    }

    private var isStill: Bool { reduceMotion || motionHeld }
    private var height: CGFloat {
        look.height(ofLines: look.showsAllLines ? line.current + 1 : 1)
    }
    private var rolledAway: CGFloat { look.showsAllLines ? .zero : CGFloat(line.current) * look.pitch }

    var body: some View {
        ZStack(alignment: .topLeading) {
            ForEach(line.drawn) { word in
                LiveWord(
                    word: word, look: look, settling: settling,
                    hasLeft: !look.showsAllLines && word.line < line.current, isStill: isStill
                )
                .offset(y: CGFloat(word.line) * look.pitch)
                // It fades in by itself.
                .transition(.identity)
            }
        }
        .animation(isStill ? nil : Motion.Voice.wordRoll) {
            $0.frame(height: height, alignment: .topLeading).offset(y: -rolledAway)
        }
        .frame(width: look.width, alignment: .topLeading)
        // One piece: a word just come moves with the others.
        .geometryGroup()
        .frame(width: look.hugsWords ? line.extent : nil, alignment: .topLeading)
        .accessibilityRepresentation {
            Text(verbatim: committed + tentative)
                .accessibilityAddTraits(.updatesFrequently)
        }
        .task(id: Heard(committed: committed, tentative: tentative, width: look.width, isOver: isOver)) {
            await stream()
        }
    }

    /// Takes what is heard now, then shows the words still waiting, each when the pace lets it.
    private func stream() async {
        guard look.width > 0 else { return }
        pace.rest(until: .now)
        line.fit(room: look.width)
        if line.words.isEmpty, !given.isEmpty {
            line.hear(committed: given, tentative: "")
            line.showAll()
        }
        withAnimation(isStill ? nil : Motion.Voice.wordChange) { line.hear(committed: committed, tentative: tentative) }
        guard !isStill, !isOver else { return line.showAll() }
        // A bubble comes with its first word in it.
        if look.hugsWords, line.words.isEmpty {
            line.endNewest()
            showNext()
        }
        await showWaiting()
        // The newest word may still be going on: it waits for the next one, or for a rest.
        try? await Task.sleep(for: Motion.Voice.wordRest)
        guard !Task.isCancelled else { return }
        pace.rest(until: .now)
        line.endNewest()
        await showWaiting()
    }

    /// A bubble's edge, its height and the words before glide together as one more comes.
    private func showNext() {
        guard look.hugsWords else { return line.showNext() }
        withAnimation(Motion.Voice.wordSlide) { line.showNext() }
    }

    private func showWaiting() async {
        while line.waiting > 0, !Task.isCancelled {
            if pace.isDue(at: .now, waiting: line.waiting) { showNext() }
            try? await Task.sleep(for: Motion.Voice.wordFrame)
        }
    }
}

/// One word: it fades in once, where it stands; a better hearing of it cross-fades in the same place.
private struct LiveWord: View {
    let word: LiveWordsLine.Word
    let look: LiveWords.Look
    let settling: Color
    /// Its line has rolled away.
    let hasLeft: Bool
    let isStill: Bool
    @State private var hasCome = false

    /// In a bubble, once its edge has made room for it.
    private var comes: Animation {
        look.hugsWords ? Motion.Voice.wordIn.delay(Motion.Voice.wordRoom) : Motion.Voice.wordIn
    }

    var body: some View {
        ZStack(alignment: .leading) {
            Text(verbatim: word.text)
                .id(word.text)
                .transition(.opacity)
        }
        .animation(isStill ? nil : Motion.Voice.wordChange, value: word.text)
        .font(look.text)
        .lineLimit(1)
        .frame(width: look.width, height: look.lineHeight, alignment: .leading)
        .animation(isStill ? nil : Motion.Voice.wordSettle) {
            $0.foregroundStyle(word.isSettled ? Palette.primaryText : settling)
        }
        .opacity(hasCome || isStill ? 1 : 0)
        .animation(isStill ? nil : Motion.Voice.wordRoll) { $0.opacity(hasLeft ? 0 : 1) }
        .animation(isStill ? nil : Motion.Voice.wordSlide) { $0.offset(x: word.x) }
        .onAppear { withAnimation(isStill ? nil : comes) { hasCome = true } }
    }
}

/// Where each dictated word stands.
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
        var width: CGFloat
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

    private var room: CGFloat
    private let gap: CGFloat
    private let showsAllLines: Bool
    private let width: (String) -> CGFloat
    private var heard: [Piece] = []
    private var settled = 0
    /// The newest word may still be going on, so it isn't shown yet.
    private var newestIsOpen = false
    private(set) var words: [Word] = []

    /// `gap` stands between two words; `showsAllLines` when the lines before the current one can still be seen.
    init(
        room: CGFloat, gap: CGFloat = Spacing.xSmall, showsAllLines: Bool = false, width: @escaping (String) -> CGFloat
    ) {
        self.room = room
        self.gap = gap
        self.showsAllLines = showsAllLines
        self.width = width
    }

    /// The line showing.
    var current: Int { words.last?.line ?? 0 }
    /// How wide the widest line on show is.
    var extent: CGFloat { words.map { $0.x + $0.width }.max()?.rounded(.up) ?? .zero }
    /// The words on show: every line, or the current one and the one rolling away above it.
    var drawn: ArraySlice<Word> {
        guard !showsAllLines else { return words[...] }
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
            words[index].width = width(heard[index].text)
            if showsAllLines || words[index].line == current, moved == nil { moved = index }
        }
        guard let moved else { return }
        // Alone on show, the line keeps its first word; with every line on show, the words after wrap as text does.
        for index in words.indices[moved...] where showsAllLines || words[index].x > 0 { place(index) }
    }

    /// Wraps the words again when the room changes.
    mutating func fit(room: CGFloat) {
        guard room != self.room else { return }
        self.room = room
        for index in words.indices { place(index) }
    }

    mutating func showNext() {
        guard waiting > 0 else { return }
        let index = words.count
        let text = heard[index].text
        words.append(Word(index: index, text: text, isSettled: index < settled, width: width(text)))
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
        let x = before.x + before.width + (heard[index].follows ? .zero : gap)
        let fits = x + words[index].width <= room
        words[index].line = fits ? before.line : before.line + 1
        words[index].x = fits ? x : .zero
    }

    /// The longest piece, characters: short enough to fit a line.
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
}

extension Character {
    /// A Chinese or Japanese character: a line may break at any of them.
    fileprivate var isWrittenWithoutSpaces: Bool {
        unicodeScalars.first.map { $0.properties.isIdeographic || (0x3040...0x30FF).contains($0.value) } ?? false
    }
}

/// When the next word shows: at a rate that follows how many wait, changing smoothly.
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
        LiveWords(
            committed: "Ask Priya whether the meter shipment can move to Thursday because", tentative: " the warehouse",
            look: .composer(width: Layout.dictationHUDTextWidth), settling: Palette.tertiaryText)
    }
    .padding(Spacing.large)
    .background(Palette.page)
    .motionStill(true)
}
