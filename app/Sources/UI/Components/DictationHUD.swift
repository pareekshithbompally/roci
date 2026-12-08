import SwiftUI

/// Dictating into another app: Hex's HUD (`anomalyco/hex` `src/rune_hud/`) with Roci's line. A glass pill under the
/// menu bar holding the Horizon line at its pill size; it narrows while the words are worked on.
///
/// The glass is the system's clear Liquid Glass with only the dimming layer Apple asks for under it
/// (`Palette.glassDimming`); nothing else is drawn on it. Motion has one spring, `Motion.Voice.morph`: the caller
/// animates `isUp` with it (so it knows when the HUD has left), and the width follows the phase on the same spring.
public struct DictationHUD: View {
    private let isUp: Bool
    private let phase: VoicePill.Phase
    private let bands: [Float]
    private let label: String
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// `bands`: each voice band's loudness, dBFS; `label`: what it's doing, for VoiceOver.
    public init(isUp: Bool, phase: VoicePill.Phase, bands: [Float], label: String) {
        self.isUp = isUp
        self.phase = phase
        self.bands = bands
        self.label = label
    }

    /// Listening it's full width; transcribing, done or failed it narrows to the working width.
    private var width: CGFloat {
        phase == .starting || phase == .recording ? Layout.dictationHUDWidth : Layout.dictationHUDWorkingWidth
    }

    public var body: some View {
        ZStack {
            if isUp {
                HorizonView(stage: HorizonView.Stage(phase), bands: bands, label: label, size: .pill)
                    // On the dimmed glass the line takes its bright, dark-appearance colours.
                    .environment(\.colorScheme, .dark)
                    .frame(width: width, height: Layout.dictationHUDHeight)
                    .clipShape(.capsule)
                    .glassEffect(.clear, in: .capsule)
                    .background(Palette.glassDimming, in: .capsule)
                    .animation(Motion.Voice.animation(Motion.Voice.morph, reduceMotion: reduceMotion), value: width)
                    .transition(PoseTransition(pose: reduceMotion ? Motion.Voice.faded : Motion.Voice.hudHidden))
            }
        }
    }
}

// MARK: - Previews (internal: Prefire's snapshot tests copy the preview bodies)

struct DictationHUDPreview: View {
    let phase: VoicePill.Phase

    var body: some View {
        ZStack {
            Text("The quick brown fox jumps over the lazy dog, then dictates a note into the open document.")
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .frame(width: Layout.dictationHUDWidth * 2)
            DictationHUD(isUp: true, phase: phase, bands: [-18, -24, -30], label: "Recording")
        }
        .padding(Spacing.large)
        .background(Palette.page)
        .motionStill(true)
    }
}

#Preview("Dictation HUD") {
    VStack(spacing: Spacing.large) {
        DictationHUDPreview(phase: .recording)
        DictationHUDPreview(phase: .transcribing)
        DictationHUDPreview(phase: .failed)
    }
}
