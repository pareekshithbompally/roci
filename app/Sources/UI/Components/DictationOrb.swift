import SwiftUI

/// Dictating into another app: the Horizon line, every wave fitted in, on a round piece of clear Liquid Glass floating
/// under the menu bar. The glass is the system's own, with only the dimming layer Apple asks for under clear glass
/// (`Palette.glassDimming`), so the line reads on any page; nothing else is drawn on it. It comes and goes with
/// `isUp`: the glass materializes, and the line draws out from its centre and back into it.
public struct DictationOrb: View {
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

    public var body: some View {
        GlassEffectContainer {
            if isUp {
                HorizonView(stage: HorizonView.Stage(phase), bands: bands, label: label, fitsWaves: true)
                    // On the dimmed glass the line takes its bright, dark-appearance colours.
                    .environment(\.colorScheme, .dark)
                    .frame(width: Layout.dictationOrb - 2 * Layout.dictationOrbLineInset)
                    .frame(width: Layout.dictationOrb, height: Layout.dictationOrb)
                    .clipShape(.circle)
                    .glassEffect(.clear, in: .circle)
                    .background(Palette.glassDimming, in: .circle)
                    .glassEffectTransition(.materialize)
                    .transition(PoseTransition(pose: Motion.Voice.faded))
            }
        }
        .animation(
            Motion.Voice.animation(isUp ? Motion.Voice.softIn : Motion.Voice.softOut, reduceMotion: reduceMotion),
            value: isUp)
    }
}

// MARK: - Previews (internal: Prefire's snapshot tests copy the preview bodies)

struct DictationOrbPreview: View {
    let phase: VoicePill.Phase

    var body: some View {
        ZStack {
            Text("The quick brown fox jumps over the lazy dog, then dictates a note into the open document.")
                .font(Typography.body)
                .foregroundStyle(Palette.primaryText)
                .frame(width: Layout.dictationOrb * 3)
            DictationOrb(isUp: true, phase: phase, bands: [-18, -24, -30], label: "Recording")
        }
        .padding(Spacing.large)
        .background(Palette.page)
        .motionStill(true)
    }
}

#Preview("Dictation orb") {
    VStack(spacing: Spacing.large) {
        DictationOrbPreview(phase: .recording)
        DictationOrbPreview(phase: .transcribing)
        DictationOrbPreview(phase: .failed)
    }
}
