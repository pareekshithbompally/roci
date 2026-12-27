#if os(iOS)
    import SwiftUI

    /// What starts a dictation in the keyboard: the ship at rest on the voice's line, or a note in its place. Pressed,
    /// the ship flies off the top and leaves the line to the voice.
    struct LaunchLine: View {
        let title: String
        let note: String?
        /// The dictation it started is under way.
        let isOpen: Bool
        /// Suggestions stand beside it.
        var isNarrow = false
        let action: () -> Void
        @State private var flight = Flight.held
        private let silence = HorizonLevels()
        @Environment(\.accessibilityReduceMotion) private var reduceMotion

        /// `gone`: it has flown, and the line isn't back for it yet.
        private enum Flight { case held, thrown, gone }

        var body: some View {
            Button(action: action) {
                ZStack {
                    if let note { words(note) } else { rest }
                }
                .frame(maxWidth: isNarrow ? Layout.launchWidth : .infinity, maxHeight: .infinity)
                .contentShape(.rect)
            }
            .buttonStyle(Pressed())
            .haptic(Haptic.caught, trigger: flight) { $1 == .thrown }
            .onChange(of: isOpen) { _, isOpen in
                if isOpen { launch() }
            }
            .onChange(of: flight == .gone && !isOpen) { _, isAwaited in
                if isAwaited { withAnimation(Motion.standard) { flight = .held } }
            }
            .accessibilityLabel(title)
            .accessibilityValue(note ?? "")
        }

        private func words(_ note: String) -> some View {
            Text(note)
                .font(Typography.callout)
                .foregroundStyle(Palette.secondaryText)
                .multilineTextAlignment(.center)
                .lineLimit(2)
                .padding(.horizontal, Spacing.medium)
        }

        private var rest: some View {
            ZStack {
                // Still, so a keyboard only typed on draws no frames.
                HorizonView(stage: .recording, levels: silence, label: title)
                    .motionStill(true)
                    .opacity(isOpen || isNarrow ? 0 : 1)
                RollingMark(
                    size: Layout.launchMark, turn: flight == .thrown ? Motion.launchRoll : .zero, fill: 1
                )
                .offset(y: flight == .thrown ? -Layout.launchClimb : .zero)
                .opacity(shipOpacity)
            }
        }

        private var shipOpacity: Double {
            switch flight {
            case .thrown: 1
            case .held: isOpen ? 0 : 1
            case .gone: 0
            }
        }

        private func launch() {
            guard !reduceMotion, flight == .held else { return }
            withAnimation(Motion.launch) {
                flight = .thrown
            } completion: {
                flight = .gone
            }
        }

        /// It gives under the finger.
        private struct Pressed: ButtonStyle {
            func makeBody(configuration: Configuration) -> some View {
                configuration.label
                    .scaleEffect(configuration.isPressed ? Motion.pressScale : 1)
                    .motion(Motion.quick, value: configuration.isPressed)
            }
        }
    }

    #Preview("Launch line") {
        @Previewable @State var isOpen = false
        VStack(spacing: Spacing.large) {
            LaunchLine(title: "Dictate", note: nil, isOpen: isOpen) {
                withAnimation(Motion.emphasized) { isOpen = true }
            }
            LaunchLine(title: "Dictate", note: "To dictate, allow Full Access in Settings", isOpen: false) {}
            Button("Back") { withAnimation(Motion.emphasized) { isOpen = false } }
        }
        .padding(Spacing.large)
        .background(Palette.layer2)
    }
#endif
