import SwiftUI

/// Dictating into another app: a glass pill under the menu bar (Hex's HUD, `anomalyco/hex` `src/rune_hud/`) holding the
/// composer's own Horizon line in miniature: drawn at its own size with its own physics, then scaled across and up
/// (`Layout.dictationHUDLineScale`) so the waves keep their height. It narrows while the words are worked on.
///
/// While a streaming model hears the words, they show in a small glass capsule beside the pill. Until the microphone is
/// live the line rests, dim, so speaking waits for it to wake. A dictation pasted elsewhere ends
/// with where its words went (`Outcome`): a check, or where they're kept.
///
/// The glass is the system's own, nothing on it: it and the line follow the app's appearance together, so the line is
/// always on the ground its colours were made for. Motion has one spring, `Motion.Voice.morph`: the caller animates
/// `isUp` with it (so it knows when the HUD has left), and the width follows the phase on the same spring.
public struct DictationHUD: View {
    /// How a dictation into another app ended, shown in place of the line before the HUD leaves.
    public enum Outcome: Sendable, Equatable {
        /// The words landed where the cursor was.
        case pasted
        /// They couldn't: `note` says where they're kept.
        case kept(note: String)
    }

    private let isUp: Bool
    private let phase: VoicePill.Phase
    private let levels: HorizonLevels
    private let label: String
    private let outcome: Outcome?
    private let committed: String
    private let tentative: String
    /// Which ends of the pill and the words line up (the screen edge it is near decides), and whether the words sit
    /// above it (low on the screen).
    private let wordsAlignment: HorizontalAlignment
    private let wordsAbove: Bool
    /// The pill was dragged somewhere new.
    private let onMoved: (() -> Void)?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// `levels`: each voice band's newest loudness, read by the line as it draws; `label`: what it's doing, for VoiceOver; `outcome`: how it ended, once
    /// known; `committed` / `tentative`: the live words, firm and still settling (empty when the model doesn't stream);
    /// `wordsAlignment` / `wordsAbove`: where the words sit against the pill; `onMoved`: the pill, dragged, moves its
    /// window (the system's own drag) and says so when let go; nil keeps it still.
    public init(
        isUp: Bool, phase: VoicePill.Phase, levels: HorizonLevels, label: String, outcome: Outcome? = nil,
        committed: String = "", tentative: String = "", wordsAlignment: HorizontalAlignment = .center,
        wordsAbove: Bool = false, onMoved: (() -> Void)? = nil
    ) {
        self.isUp = isUp
        self.phase = phase
        self.levels = levels
        self.label = label
        self.outcome = outcome
        self.committed = committed
        self.tentative = tentative
        self.wordsAlignment = wordsAlignment
        self.wordsAbove = wordsAbove
        self.onMoved = onMoved
    }

    /// The live words show while the voice is heard and worked on, never over the ending.
    private var showsWords: Bool {
        outcome == nil && (phase == .recording || phase == .transcribing)
            && !(committed.isEmpty && tentative.isEmpty)
    }

    /// Listening it's full width; transcribing, done or failed it narrows to the working width.
    private var width: CGFloat {
        phase == .starting || phase == .recording || isKept ? Layout.dictationHUDWidth : Layout.dictationHUDWorkingWidth
    }

    private var isKept: Bool {
        if case .kept = outcome { true } else { false }
    }

    private var morph: Animation { Motion.Voice.animation(Motion.Voice.morph, reduceMotion: reduceMotion) }

    /// One unit: a slot above, the pill, a slot below; the words only ever sit in a slot, so never on the pill.
    public var body: some View {
        VStack(spacing: Layout.dictationHUDTextGap) {
            slot(above: true)
            pill
            slot(above: false)
        }
        .animation(morph, value: showsWords)
        .animation(morph, value: wordsAlignment)
        .animation(morph, value: wordsAbove)
    }

    /// The words' room on one side, as tall as the pill so the pill stays centred.
    private func slot(above: Bool) -> some View {
        ZStack {
            if isUp, showsWords, wordsAbove == above {
                words
                    .frame(width: width, alignment: Alignment(horizontal: wordsAlignment, vertical: .center))
                    .transition(.opacity)
            }
        }
        .frame(height: Layout.dictationHUDHeight, alignment: above ? .bottom : .top)
    }

    private var pill: some View {
        ZStack {
            if isUp {
                ZStack {
                    if let outcome {
                        ending(outcome).transition(.opacity.combined(with: .scale(scale: Motion.Voice.hudHidden.scale)))
                    } else {
                        line.transition(.opacity)
                    }
                }
                .frame(width: width, height: Layout.dictationHUDHeight)
                .clipShape(.capsule)
                .glassEffect(.regular, in: .capsule)
                .animation(morph, value: width)
                .animation(morph, value: outcome)
                .transition(PoseTransition(pose: reduceMotion ? Motion.Voice.faded : Motion.Voice.hudHidden))
                .gesture(WindowDragGesture().onEnded { _ in onMoved?() }, isEnabled: onMoved != nil)
            }
        }
    }

    /// The live words on one line, each staying where it lands (`LiveWords`).
    private var words: some View {
        LiveWords(committed: committed, tentative: tentative).accessibilityHidden(true)
    }

    /// The composer's line at its own size, scaled into the pill; until the microphone is live it rests, dim.
    private var line: some View {
        let scale = Layout.dictationHUDLineScale
        let waiting = phase == .starting
        return HorizonView(stage: HorizonView.Stage(phase), levels: waiting ? HorizonLevels() : levels, label: label)
            .frame(width: width / scale.width)
            .scaleEffect(x: scale.width, y: scale.height)
            .opacity(waiting ? Motion.Voice.hudWaitingOpacity : 1)
            .animation(morph, value: waiting)
    }

    /// The ending: a check once the words landed; where they're kept when they couldn't.
    @ViewBuilder private func ending(_ outcome: Outcome) -> some View {
        switch outcome {
        case .pasted:
            Image(systemName: "checkmark")
                .font(Typography.callout)
                .fontWeight(SymbolWeight.control)
                .foregroundStyle(Palette.success)
                .accessibilityLabel(Text("Pasted"))
        case .kept(let note):
            Label(note, systemImage: "doc.on.clipboard")
                .font(Typography.caption)
                .foregroundStyle(Palette.secondaryText)
                .lineLimit(1)
        }
    }
}

// MARK: - Previews (internal: Prefire's snapshot tests copy the preview bodies)

struct DictationHUDPreview: View {
    let phase: VoicePill.Phase
    var outcome: DictationHUD.Outcome?
    var words = ""

    var body: some View {
        ZStack {
            Text("The quick brown fox jumps over the lazy dog, then dictates a note into the open document.")
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .frame(width: Layout.dictationHUDWidth + 2 * Spacing.xxLarge)
            DictationHUD(
                isUp: true, phase: phase, levels: HorizonLevels([-16, -22, -30]), label: "Recording", outcome: outcome,
                committed: words)
        }
        .padding(Spacing.large)
        .background(Palette.page)
        .motionStill(true)
    }
}

#Preview("Dictation HUD") {
    VStack(spacing: Spacing.large) {
        DictationHUDPreview(phase: .starting)
        DictationHUDPreview(phase: .recording, words: "Ask Priya whether the meter shipment can move to Thursday")
        DictationHUDPreview(phase: .transcribing)
        DictationHUDPreview(phase: .failed)
        DictationHUDPreview(phase: .done, outcome: .pasted)
        DictationHUDPreview(phase: .done, outcome: .kept(note: "Copied · in Dictations"))
    }
}
