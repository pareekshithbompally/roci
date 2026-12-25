import SwiftUI

/// The composer while voice is on, dictating or in a conversation: one row with ✕, the form and its buttons, no text.
public struct VoicePill: View {
    /// Where the capture is. After it ends the row holds a moment (`Motion.Voice.Hold`) in one of the last three.
    public enum Phase: Sendable, Equatable {
        /// The mic warming up: a flat line, only ✕.
        case starting
        /// Listening: Stop and Send.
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

    /// What the buttons say; the caller's copy, never written here.
    public struct Words: Sendable {
        public let cancel: String
        public let stop: String
        public let send: String

        public init(cancel: String, stop: String, send: String) {
            self.cancel = cancel
            self.stop = stop
            self.send = send
        }
    }

    /// One of the buttons after the form.
    public struct Action {
        let systemImage: String
        let role: RoundButton.Role
        let help: String
        let isEnabled: Bool
        let run: () -> Void

        public init(
            systemImage: String, role: RoundButton.Role, help: String, isEnabled: Bool = true, run: @escaping () -> Void
        ) {
            self.systemImage = systemImage
            self.role = role
            self.help = help
            self.isEnabled = isEnabled
            self.run = run
        }
    }

    private let stage: HorizonView.Stage
    private let folds: Bool
    private let levels: HorizonLevels
    private let label: String
    private let cancel: Action
    private let actions: [Action]
    private let showsCancel: Bool
    private let showsActions: Bool

    /// `levels`: each voice band's newest loudness, read by the line as it draws; `label`: what it is doing.
    public init(
        phase: Phase, levels: HorizonLevels, label: String, words: Words, onCancel: @escaping () -> Void,
        onStop: @escaping () -> Void, onSend: (() -> Void)?
    ) {
        self.levels = levels
        self.label = label
        stage = HorizonView.Stage(phase)
        folds = false
        cancel = Action(systemImage: "xmark", role: .cancel, help: words.cancel, run: onCancel)
        actions = [
            Action(systemImage: "stop.fill", role: .secondary, help: words.stop, run: onStop),
            Action(systemImage: "arrow.up", role: .primary, help: words.send, isEnabled: onSend != nil) { onSend?() },
        ]
        // ✕ shows from the mic press until the words are in.
        showsCancel = phase == .starting || phase == .recording || phase == .transcribing
        showsActions = phase == .recording
    }

    /// A voice conversation's row: `end` in ✕'s place, and its own `actions`.
    public init(
        conversation stage: HorizonView.Stage, levels: HorizonLevels, label: String, end: Action, actions: [Action]
    ) {
        self.stage = stage
        self.levels = levels
        self.label = label
        self.actions = actions
        cancel = end
        folds = true
        showsCancel = true
        showsActions = true
    }

    /// Fades in and out in place; leaving, its line draws back into its centre.
    public static var transition: some Transition { PoseTransition(pose: Motion.Voice.faded) }

    public var body: some View {
        HStack(spacing: Spacing.small) {
            Self.button(cancel).modifier(Shown(isShown: showsCancel))
            HorizonView(stage: stage, levels: levels, label: label, folds: folds)
                .frame(maxWidth: .infinity)
                .help(label)
            HStack(spacing: Spacing.small) {
                ForEach(actions.indices, id: \.self) { Self.button(actions[$0]) }
            }
            .modifier(Shown(isShown: showsActions))
        }
        .padding(.horizontal, Spacing.small)
        .frame(height: Layout.voiceRow)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(label)
        .background {
            // Esc cancels.
            Button(action: cancel.run) { EmptyView() }
                .buttonStyle(.plain)
                .keyboardShortcut(.cancelAction)
                .accessibilityHidden(true)
        }
    }

    static func button(_ action: Action) -> some View {
        RoundButton(systemImage: action.systemImage, role: action.role, help: action.help, action: action.run)
            .disabled(!action.isEnabled)
    }

    /// A button that keeps its place while it is away, so the line never moves.
    private struct Shown: ViewModifier {
        let isShown: Bool
        @Environment(\.accessibilityReduceMotion) private var reduceMotion

        func body(content: Content) -> some View {
            content
                .opacity(isShown ? 1 : 0)
                .allowsHitTesting(isShown)
                .accessibilityHidden(!isShown)
                .animation(
                    Motion.Voice.animation(
                        isShown ? Motion.Voice.fadeIn : Motion.Voice.fadeOut, reduceMotion: reduceMotion),
                    value: isShown)
        }
    }
}

/// Moves a view from `pose` to where it stands on insertion, or to `pose` on removal.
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
    cancel: "Cancel voice input", stop: "Stop and put the words in the box", send: "Send")

/// The row on the composer's surface, light and dark, with what is over it.
struct VoicePillPreview: View {
    let phase: VoicePill.Phase
    var levels = HorizonLevels([-18, -24, -32])
    var committed = ""
    var tentative = ""
    var notice: SpokenWords.Notice?
    var label = "Recording"

    var body: some View {
        VStack(spacing: .zero) {
            ForEach([ColorScheme.light, .dark], id: \.self) { scheme in
                VStack(spacing: .zero) {
                    SpokenWords(
                        committed: committed, tentative: tentative, isOver: phase != .recording, notice: notice)
                    VoicePill(
                        phase: phase, levels: levels, label: label, words: previewWords, onCancel: {}, onStop: {},
                        onSend: {}
                    )
                    .floatingSurface(cornerRadius: Radius.composer)
                }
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
        notice: .liveLost("Live text stopped — the recording will be transcribed"), label: "Transcribing")
}

#Preview("Voice pill failed") {
    VoicePillPreview(phase: .failed, notice: .failed("Couldn’t transcribe"), label: "Transcription failed")
}
