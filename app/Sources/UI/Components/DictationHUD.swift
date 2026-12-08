import SwiftUI

/// Dictating into another app: a glass pill under the menu bar (Hex's HUD, `anomalyco/hex` `src/rune_hud/`) holding the
/// composer's own Horizon line in miniature: drawn at its own size with its own physics, then scaled across and up
/// (`Layout.dictationHUDLineScale`) so the waves keep their height. It narrows while the words are worked on.
///
/// Until the microphone is live the line rests, dim, so speaking waits for it to wake. A dictation pasted elsewhere ends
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
    private let bands: [Float]
    private let label: String
    private let outcome: Outcome?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// `bands`: each voice band's loudness, dBFS; `label`: what it's doing, for VoiceOver; `outcome`: how it ended, once
    /// known.
    public init(isUp: Bool, phase: VoicePill.Phase, bands: [Float], label: String, outcome: Outcome? = nil) {
        self.isUp = isUp
        self.phase = phase
        self.bands = bands
        self.label = label
        self.outcome = outcome
    }

    /// Listening it's full width; transcribing, done or failed it narrows to the working width.
    private var width: CGFloat {
        phase == .starting || phase == .recording || isKept ? Layout.dictationHUDWidth : Layout.dictationHUDWorkingWidth
    }

    private var isKept: Bool {
        if case .kept = outcome { true } else { false }
    }

    private var morph: Animation { Motion.Voice.animation(Motion.Voice.morph, reduceMotion: reduceMotion) }

    public var body: some View {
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
            }
        }
    }

    /// The composer's line at its own size, scaled into the pill; until the microphone is live it rests, dim.
    private var line: some View {
        let scale = Layout.dictationHUDLineScale
        let waiting = phase == .starting
        return HorizonView(stage: HorizonView.Stage(phase), bands: waiting ? [] : bands, label: label)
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

    var body: some View {
        ZStack {
            Text("The quick brown fox jumps over the lazy dog, then dictates a note into the open document.")
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .frame(width: Layout.dictationHUDWidth + 2 * Spacing.xxLarge)
            DictationHUD(isUp: true, phase: phase, bands: [-16, -22, -30], label: "Recording", outcome: outcome)
        }
        .padding(Spacing.large)
        .background(Palette.page)
        .motionStill(true)
    }
}

#Preview("Dictation HUD") {
    VStack(spacing: Spacing.large) {
        DictationHUDPreview(phase: .starting)
        DictationHUDPreview(phase: .recording)
        DictationHUDPreview(phase: .transcribing)
        DictationHUDPreview(phase: .failed)
        DictationHUDPreview(phase: .done, outcome: .pasted)
        DictationHUDPreview(phase: .done, outcome: .kept(note: "Copied · in Dictations"))
    }
}
