import SwiftUI

/// The composer while dictating (the old app's VoicePill): the words as they're spoken, and under them the Horizon line
/// with ✕, the clock, Stop (the words go into the box) and Send (they're sent). Presentational: it shows the values it's
/// given and calls back; it moves no layout. Bring it in and take it away with `VoicePill.transition(exit:reduceMotion:)`
/// on `Motion.Voice.softIn` / `softOut`, so its line draws back into its centre as it leaves.
public struct VoicePill: View {
    /// Where the capture is. After it ends the pill holds a moment (`Motion.Voice.Hold`) in one of the last three.
    public enum Phase: Sendable, Equatable {
        /// The mic warming up: a flat line, only ✕.
        case starting
        /// Listening: the clock, Stop and Send.
        case recording
        /// The words being transcribed.
        case transcribing
        /// The words went into the box or were sent.
        case done
        /// Nothing was heard.
        case empty
        /// Transcription failed.
        case failed
    }

    /// Which way the pill leaves: settling back down (into the box, a cancel, a message), or lifted toward the
    /// conversation with the message its words became.
    public enum Exit: Sendable {
        case settle, lift
    }

    /// What the pill says; the caller's copy table, never written here.
    public struct Words: Sendable {
        public let placeholder: String
        public let transcribing: String
        public let failed: String
        public let empty: String
        public let liveLost: String
        public let cancel: String
        public let stop: String
        public let send: String

        public init(
            placeholder: String, transcribing: String, failed: String, empty: String, liveLost: String,
            cancel: String, stop: String, send: String
        ) {
            self.placeholder = placeholder
            self.transcribing = transcribing
            self.failed = failed
            self.empty = empty
            self.liveLost = liveLost
            self.cancel = cancel
            self.stop = stop
            self.send = send
        }
    }

    private let phase: Phase
    private let levels: HorizonLevels
    private let committed: String
    private let tentative: String
    private let liveLost: Bool
    private let elapsed: TimeInterval
    private let label: String
    /// The speech model transcribing it, named beside the words.
    private let model: ModelBadge?
    private let words: Words
    private let onCancel: () -> Void
    private let onStop: () -> Void
    private let onSend: (() -> Void)?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.widthClass) private var widthClass
    /// The live words' full height, measured, so their scroll view is as tall as they are up to the cap.
    @State private var liveTextHeight = Typography.spokenLineHeight
    /// Where the live words are scrolled; false `following` while the reader has scrolled back to reread.
    @State private var livePosition = ScrollPosition(edge: .bottom)
    @State private var following = true
    @State private var resuming: Task<Void, Never>?
    /// The beat on screen as of the last change: in the render where `beat` changes it is still the old one, so the new
    /// beat knows to wait for it to fade out first.
    @State private var lastBeat: Beat?

    /// `levels`: each voice band's newest loudness, read by the line as it draws; `committed` / `tentative`: the live words, firm and still settling;
    /// `liveLost`: the live words stopped and the recording will be transcribed instead; `elapsed`: seconds recorded;
    /// `label`: what the pill is doing, for VoiceOver; `model`: the speech model transcribing it; `onSend`: nil while a
    /// message can't go out.
    public init(
        phase: Phase, levels: HorizonLevels, committed: String, tentative: String, liveLost: Bool = false,
        elapsed: TimeInterval, label: String, model: ModelBadge? = nil, words: Words, onCancel: @escaping () -> Void,
        onStop: @escaping () -> Void, onSend: (() -> Void)?
    ) {
        self.phase = phase
        self.levels = levels
        self.committed = committed
        self.tentative = tentative
        self.liveLost = liveLost
        self.elapsed = elapsed
        self.label = label
        self.model = model
        self.words = words
        self.onCancel = onCancel
        self.onStop = onStop
        self.onSend = onSend
    }

    /// The pill's entrance from just below its slot and its exit by `exit`; Reduce Motion: fades only. Its line draws
    /// back into its centre as it leaves.
    public static func transition(exit: Exit, reduceMotion: Bool) -> some Transition {
        AsymmetricTransition(
            insertion: PoseTransition(pose: reduceMotion ? Motion.Voice.faded : Motion.Voice.pillCollapsed),
            removal: PoseTransition(
                pose: reduceMotion
                    ? Motion.Voice.faded : exit == .lift ? Motion.Voice.pillLifted : Motion.Voice.pillCollapsed))
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            // The model on the words' line at the end, fading in as it is known; alone, it keeps to the end.
            HStack(alignment: .top, spacing: Spacing.small) {
                liveText
                Spacer(minLength: .zero)
                if let model { model.transition(.opacity) }
            }
            .motion(Motion.quick, value: model != nil)
            .padding(.horizontal, Spacing.medium)
            // Narrow, the line runs across the whole box on its own row; wide, the controls stand at its ends.
            if widthClass == .compact {
                line
                HStack(spacing: Spacing.small) {
                    cancel
                    Spacer(minLength: .zero)
                    trailing
                }
                .padding(.horizontal, Spacing.medium)
            } else {
                HStack(spacing: Spacing.small) {
                    cancel
                    line
                    trailing
                }
                .padding(.horizontal, Spacing.medium)
            }
        }
        .padding(.vertical, Spacing.medium)
        .clipShape(.rect(cornerRadius: Radius.composer))
        .floatingSurface(cornerRadius: Radius.composer)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
    }

    // MARK: State

    /// What sits at the line's end: the clock with Stop and Send while recording, "Transcribing…" while the words
    /// aren't on screen yet, an ending's message while it holds, and nothing while the mic warms up.
    private enum Beat: Hashable {
        case controls, working, failed, empty
    }

    private var beat: Beat? {
        switch phase {
        case .starting, .done: nil
        case .recording: .controls
        case .transcribing: .working
        case .failed: .failed
        case .empty: .empty
        }
    }

    private var stage: HorizonView.Stage { HorizonView.Stage(phase) }

    private var isListening: Bool { phase == .starting || phase == .recording }
    /// ✕ shows from the mic press until the words are in.
    private var isCapturing: Bool { isListening || phase == .transcribing }
    private var hasWords: Bool { !committed.isEmpty || !tentative.isEmpty }

    // MARK: Parts

    private var line: some View {
        HorizonView(stage: stage, levels: levels, label: label).frame(maxWidth: .infinity)
    }

    /// ✕ in a fixed slot, so the line never moves as it comes and goes.
    private var cancel: some View {
        ZStack {
            if isCapturing {
                RoundButton(systemImage: "xmark", role: .cancel, help: words.cancel, action: onCancel)
                    .transition(beatTransition(afterSwap: false))
            }
        }
        .frame(width: Control.small, height: Control.small)
    }

    /// The beat at the end, at the composer's control height, so the row never jumps as it swaps.
    private var trailing: some View {
        ZStack(alignment: .trailing) {
            if let beat {
                end(beat).id(beat).transition(beatTransition(afterSwap: lastBeat != nil))
            }
        }
        .frame(height: Control.small)
        .onChange(of: beat, initial: true) { _, shown in lastBeat = shown }
    }

    @ViewBuilder private func end(_ beat: Beat) -> some View {
        switch beat {
        case .controls:
            HStack(spacing: Spacing.small) {
                Text(Duration.seconds(elapsed).formatted(.time(pattern: .minuteSecond(padMinuteToLength: 2))))
                    .font(Typography.figure)
                    .foregroundStyle(Palette.secondaryText)
                RoundButton(systemImage: "stop.fill", role: .secondary, help: words.stop, action: onStop)
                RoundButton(systemImage: "arrow.up", role: .primary, help: words.send) {
                    onSend?()
                }
                .disabled(onSend == nil)
            }
        case .working:
            // Announced only while the words aren't on screen (none came live, or the live text stopped).
            if !hasWords || liveLost { message(words.transcribing, Palette.info) }
        case .failed:
            message(words.failed, Palette.failure)
        case .empty:
            message(words.empty, Palette.secondaryText)
        }
    }

    private func message(_ text: String, _ color: Color) -> some View {
        Text(text).font(Typography.figure).foregroundStyle(color)
    }

    /// The live words above the line: at most `Motion.Voice.liveTextLines` lines, the newest at the bottom, the oldest
    /// fading out at the top.
    @ViewBuilder private var liveText: some View {
        if hasWords || isListening {
            let content = VStack(alignment: .leading, spacing: Spacing.xSmall) {
                spoken
                if liveLost {
                    Text(words.liveLost).font(Typography.callout).foregroundStyle(Palette.tertiaryText)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Spacing.xSmall)
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { liveTextHeight = $0 }
            // Its own measured height up to the cap, never the space it's offered (an overlay offers one line).
            ScrollView { content }
                .scrollPosition($livePosition)
                .scrollIndicators(.never)
                .scrollDisabled(liveTextHeight <= liveTextCap)
                .defaultScrollAnchor(.bottom)
                // Following, new words keep the end in view; scrolled back, the words hold still.
                .defaultScrollAnchor(following ? .bottom : nil, for: .sizeChanges)
                .onScrollPhaseChange { old, new, context in
                    followNewest(after: old, new, context.geometry)
                }
                .scrollEdgeFade()
                .frame(height: min(liveTextHeight, liveTextCap))
        }
    }

    private var liveTextCap: CGFloat { Typography.spokenLineHeight * CGFloat(Motion.Voice.liveTextLines) }

    /// The reader scrolling the live words: scrolled back, they hold still; left still for `Motion.Voice.resume`, or
    /// brought back within `Motion.Voice.slack` of the end, they follow the newest again.
    private func followNewest(after old: ScrollPhase, _ new: ScrollPhase, _ geometry: ScrollGeometry) {
        switch new {
        case .interacting:
            resuming?.cancel()
            following = false
        case .idle where old == .interacting || old == .decelerating:
            guard geometry.contentSize.height - geometry.visibleRect.maxY > Motion.Voice.slack else {
                following = true
                return
            }
            resuming = Task {
                try? await Task.sleep(for: .seconds(Motion.Voice.resume))
                guard !Task.isCancelled else { return }
                following = true
                withAnimation(Motion.Voice.animation(Motion.Voice.softIn, reduceMotion: reduceMotion)) {
                    livePosition.scrollTo(edge: .bottom)
                }
            }
        default:
            break
        }
    }

    /// The words so far, the settling ones faint until capture ends; the placeholder while none have come.
    private var spoken: some View {
        Group {
            if hasWords {
                Text(
                    "\(Text(committed))\(Text(tentative).foregroundStyle(isListening ? Palette.tertiaryText : Palette.primaryText))"
                )
                .foregroundStyle(Palette.primaryText)
            } else {
                Text(words.placeholder).foregroundStyle(Palette.tertiaryText)
            }
        }
        .font(Typography.spoken)
        .lineSpacing(Typography.spokenLineSpacing)
        .accessibilityAddTraits(.updatesFrequently)
    }

    /// A beat swapping at the line's end: the old fades out to the left; once it has gone (`afterSwap`), the new fades
    /// in from the right after `controlInBeat`.
    private func beatTransition(afterSwap: Bool) -> AnyTransition {
        let fadeOut = reduceMotion ? Motion.Voice.reducedDuration : Motion.Voice.fadeOutDuration
        return .asymmetric(
            insertion: AnyTransition(
                PoseTransition(pose: reduceMotion ? Motion.Voice.faded : Motion.Voice.beatEnterFrom)
            )
            .animation(
                Motion.Voice.animation(Motion.Voice.fadeIn, reduceMotion: reduceMotion)
                    .delay((afterSwap ? fadeOut : 0) + Motion.Voice.controlInBeat)),
            removal: AnyTransition(
                PoseTransition(pose: reduceMotion ? Motion.Voice.faded : Motion.Voice.beatLeaveTo)
            )
            .animation(Motion.Voice.animation(Motion.Voice.fadeOut, reduceMotion: reduceMotion)))
    }
}

/// Moves a view from `pose` to where it stands on insertion, or to `pose` on removal. While it isn't in place, a
/// Horizon inside it draws back into its centre.
struct PoseTransition: Transition {
    let pose: Motion.Voice.Pose

    func body(content: Content, phase: TransitionPhase) -> some View {
        let pose = phase.isIdentity ? Motion.Voice.settled : pose
        content
            .opacity(pose.opacity)
            .scaleEffect(pose.scale)
            .offset(x: pose.x, y: pose.y)
            .environment(\.horizonPresent, phase.isIdentity)
    }
}

extension HorizonView.Stage {
    /// The line for a dictation's phase: listening until the words are in, then working, red when it failed.
    public init(_ phase: VoicePill.Phase) {
        switch phase {
        case .starting, .recording: self = .recording
        case .transcribing, .done, .empty: self = .processing
        case .failed: self = .failed
        }
    }
}

// MARK: - Previews

let previewWords = VoicePill.Words(
    placeholder: "Listening…", transcribing: "Transcribing…", failed: "Couldn’t transcribe",
    empty: "Didn’t catch anything", liveLost: "Live text stopped — the recording will be transcribed",
    cancel: "Cancel voice input", stop: "Stop and put the words in the box", send: "Send")

struct VoicePillPreview: View {
    let phase: VoicePill.Phase
    var levels = HorizonLevels([-18, -24, -32])
    var committed = ""
    var tentative = ""
    var liveLost = false
    var label = "Recording"

    var body: some View {
        VStack(spacing: 0) {
            ForEach([ColorScheme.light, .dark], id: \.self) { scheme in
                VoicePill(
                    phase: phase, levels: levels, committed: committed, tentative: tentative,
                    liveLost: liveLost, elapsed: 83, label: label, words: previewWords, onCancel: {}, onStop: {},
                    onSend: {}
                )
                .padding(.vertical, Spacing.medium)
                .background(Palette.page)
                .environment(\.colorScheme, scheme)
            }
        }
        .frame(width: Layout.chatColumn)
        .motionStill(true)
    }
}

#Preview("Voice pill recording") {
    VoicePillPreview(
        phase: .recording, committed: "Remind me to send the Q3 numbers to Priya ", tentative: "before Friday's review")
}

#Preview("Voice pill overflowing") {
    VoicePillPreview(
        phase: .recording,
        committed: String(
            repeating: "Remind me to send the Q3 numbers to Priya before Friday's review, and book the room. ",
            count: 8),
        tentative: "and ask Sam for the deck")
}

#Preview("Voice pill starting") {
    VoicePillPreview(phase: .starting, levels: HorizonLevels(), label: "Starting")
}

#Preview("Voice pill transcribing") {
    VoicePillPreview(
        phase: .transcribing, committed: "Remind me to send the Q3 numbers to Priya before Friday's review.",
        liveLost: true, label: "Transcribing")
}

#Preview("Voice pill failed") {
    VoicePillPreview(phase: .failed, label: "Transcription failed")
}
