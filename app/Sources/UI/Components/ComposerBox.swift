import SwiftUI

/// The composer's surface, with two faces: its text and controls, or one voice row with the spoken words over it.
public struct ComposerBox<Contents: View>: View {
    private let isVoice: Bool
    private let isDocked: Bool
    private let isHighlighted: Bool
    private let landsWords: Bool
    private let opensAtOnce: Bool
    private let row: VoicePill?
    private let words: SpokenWords?
    private let onClose: () -> Void
    private let onOpen: () -> Void
    private let contents: (_ showsText: Bool) -> Contents
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var face = Face.box
    /// Its height with its text, whatever its face.
    @State private var openHeight: CGFloat = 0
    /// How much of the words shows, and the room they take over the row.
    @State private var wordsTextHeight: CGFloat = 0
    @State private var wordsHeight: CGFloat = 0

    /// What is drawn: it follows `isVoice`.
    private enum Face {
        case box, voice
        /// Opening, the spoken words dropping into it as its text.
        case landing
    }

    /// `isDocked`: at the page's bottom, else centred; `landsWords`: as it opens, `words` are what its text now says;
    /// `opensAtOnce`: its words were sent, so its size is final before they rise; `onClose`, `onOpen`: it closes to the row, it is open again;
    /// `contents`: told whether its text shows, or the words still stand for it.
    public init(
        isVoice: Bool, isDocked: Bool, isHighlighted: Bool = false, landsWords: Bool = false, opensAtOnce: Bool = false,
        row: VoicePill?, words: SpokenWords?, onClose: @escaping () -> Void, onOpen: @escaping () -> Void,
        @ViewBuilder contents: @escaping (_ showsText: Bool) -> Contents
    ) {
        self.isVoice = isVoice
        self.isDocked = isDocked
        self.isHighlighted = isHighlighted
        self.landsWords = landsWords
        self.opensAtOnce = opensAtOnce
        self.row = row
        self.words = words
        self.onClose = onClose
        self.onOpen = onOpen
        self.contents = contents
    }

    /// The contents never unmount: under the voice row they are unseen and take no keys.
    public var body: some View {
        surface
            .overlay(alignment: .bottom) { spoken }
            // Centred, the row keeps the box's bottom edge, and its words need no room of their own.
            .frame(minHeight: face == .voice && !isDocked ? openHeight : nil, alignment: .bottom)
            .padding(.top, face == .voice && isDocked && words != nil ? wordsHeight : .zero)
            .animation(
                opensAtOnce ? nil : Motion.animation(Motion.Voice.softIn, reduceMotion: reduceMotion),
                value: words != nil
            )
            .onChange(of: isVoice, initial: true) { was, isVoice in
                if isVoice { close() } else if was { open() }
            }
    }

    /// Both faces are held to the bottom edge, so it opens and closes from there.
    private var surface: some View {
        ZStack(alignment: .bottom) {
            contents(face == .box)
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.height
                } action: {
                    openHeight = $0
                }
                .opacity(face == .voice ? 0 : 1)
                .allowsHitTesting(!isVoice)
                .accessibilityHidden(isVoice)
            if face == .voice {
                row.transition(VoicePill.transition)
            }
        }
        .frame(height: face == .voice ? Layout.voiceRow : nil, alignment: .bottom)
        .clipShape(.rect(cornerRadius: Radius.composer))
        .floatingSurface(cornerRadius: Radius.composer, highlighted: isHighlighted)
    }

    @ViewBuilder private var spoken: some View {
        if let words, face != .box {
            words
                .showing(lines: face == .landing ? Layout.composerMaxLines : Motion.Voice.liveTextLines) {
                    wordsTextHeight = $0
                }
                .onGeometryChange(for: CGFloat.self) {
                    $0.size.height
                } action: {
                    wordsHeight = $0
                }
                .fixedSize(horizontal: false, vertical: true)
                .offset(y: face == .landing ? drop : .zero)
                .padding(.bottom, Layout.voiceRow)
                .allowsHitTesting(face == .voice)
                .transition(SpokenWords.transition(reduceMotion: reduceMotion))
        }
    }

    /// How far the words' last line drops to stand where the box draws it.
    private var drop: CGFloat {
        let overRow = Layout.voiceRow + SpokenWords.margin
        return overRow - Layout.composerControls - max(Layout.composerMinText - wordsTextHeight, .zero)
    }

    private func close() {
        onClose()
        withAnimation(Motion.Voice.animation(Motion.Voice.softIn, reduceMotion: reduceMotion)) { face = .voice }
    }

    /// Words that are its text now drop into it, and only then does it show its own.
    private func open() {
        guard !opensAtOnce else {
            face = .box
            return onOpen()
        }
        withAnimation(Motion.Voice.animation(Motion.Voice.softOut, reduceMotion: reduceMotion)) {
            face = landsWords && !reduceMotion ? .landing : .box
        } completion: {
            // Voice may have come back on meanwhile.
            guard face != .voice else { return }
            face = .box
            onOpen()
        }
    }
}

#Preview("Composer box", traits: .fixedLayout(width: Layout.chatColumn, height: Layout.previewShort)) {
    VStack(spacing: Spacing.large) {
        ForEach([false, true], id: \.self) { isVoice in
            ComposerBox(
                isVoice: isVoice, isDocked: true,
                row: VoicePill(
                    phase: .recording, levels: HorizonLevels(), label: "Recording", words: previewWords, onCancel: {},
                    onStop: {}, onSend: {}),
                words: isVoice ? SpokenWords(committed: "Remind me to call Priya", tentative: "", isOver: false) : nil,
                onClose: {}, onOpen: {}
            ) { _ in
                Text("Ask anything").padding(Spacing.medium).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    .padding(Spacing.large)
    .background(Palette.page)
    .motionStill(true)
}
