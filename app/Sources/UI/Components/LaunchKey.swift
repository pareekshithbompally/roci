#if os(iOS)
    import SwiftUI

    /// The keyboard's main key: the ship on slow, living colour. Pressed, the ship is off, and the key flattens into the
    /// line the voice then moves.
    struct LaunchKey: View {
        let title: String
        /// The dictation it started is under way: the key has given way to it.
        let isOpen: Bool
        let action: () -> Void
        @State private var flight = Flight.held
        @ScaledSize(limit: Layout.controlGrowth) private var height = Layout.launchKey
        @Environment(\.isEnabled) private var isEnabled
        @Environment(\.accessibilityReduceMotion) private var reduceMotion

        /// `gone`: it has flown, and the key isn't back for it yet.
        private enum Flight { case held, thrown, gone }

        var body: some View {
            Button(action: launch) {
                HStack(spacing: Spacing.small) {
                    ship
                    Text(title)
                        .font(Typography.section)
                        .opacity(isOpen ? 0 : 1)
                        .motion(Motion.quick, value: isOpen)
                }
                .foregroundStyle(ink)
                .frame(maxWidth: .infinity)
                .frame(height: height)
                .background {
                    if !isOpen { ground.transition(reduceMotion ? .opacity : .flattened) }
                }
                .contentShape(.capsule)
            }
            .buttonStyle(Pressed())
            .haptic(Haptic.caught, trigger: flight) { $1 == .thrown }
            .onChange(of: flight == .gone && !isOpen) { _, isAwaited in
                if isAwaited { withAnimation(Motion.standard) { flight = .held } }
            }
        }

        private var ink: Color { isEnabled ? Palette.onAccent : Palette.tertiaryText }

        private var ship: some View {
            RollingMark(
                size: Layout.refreshMark, turn: flight == .thrown ? Motion.launchRoll : .zero, fill: 0, color: ink
            )
            .background(alignment: .bottom) { trail }
            .offset(y: flight == .thrown ? -Layout.launchClimb : .zero)
            .opacity(shipOpacity)
        }

        /// What it leaves behind it, longer as it climbs.
        private var trail: some View {
            Capsule()
                .fill(LinearGradient(colors: [Palette.glowCompanion, .clear], startPoint: .top, endPoint: .bottom))
                .frame(width: Spacing.small, height: height)
                .scaleEffect(y: flight == .thrown ? 1 : 0, anchor: .top)
                .offset(y: height)
                // Nothing as the ship dips, when its growth runs below zero.
                .opacity(flight == .thrown ? 1 : 0)
        }

        private var shipOpacity: Double {
            switch flight {
            case .thrown: 1
            case .held: isOpen ? 0 : 1
            case .gone: 0
            }
        }

        @ViewBuilder private var ground: some View {
            if isEnabled { LivingColor().clipShape(.capsule) } else { Capsule().fill(Palette.fill) }
        }

        private func launch() {
            action()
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

    /// The key's colours, twice as wide as it and drifting across: painted once, then only moved.
    private struct LivingColor: View {
        @State private var isAcross = false
        @Environment(\.accessibilityReduceMotion) private var reduceMotion
        @Environment(\.motionHeld) private var motionHeld

        var body: some View {
            GeometryReader { place in
                MeshGradient(
                    width: Banner.columns, height: Banner.rows, points: Banner.points, colors: Banner.launch,
                    colorSpace: .perceptual
                )
                .frame(width: place.size.width * 2)
                .offset(x: isAcross ? -place.size.width : .zero)
            }
            .onAppear {
                guard !reduceMotion, !motionHeld else { return }
                withAnimation(Motion.colorDrift) { isAcross = true }
            }
        }
    }

    extension AnyTransition {
        /// Pressed flat into a line of light, and back.
        fileprivate static var flattened: AnyTransition {
            .modifier(active: Flattened(isFlat: true), identity: Flattened(isFlat: false))
        }
    }

    private struct Flattened: ViewModifier {
        let isFlat: Bool

        func body(content: Content) -> some View {
            content.scaleEffect(y: isFlat ? Motion.flatScale : 1, anchor: .bottom).opacity(isFlat ? 0 : 1)
        }
    }

    #Preview("Launch key") {
        @Previewable @State var isOpen = false
        VStack(spacing: Spacing.large) {
            LaunchKey(title: "Dictate", isOpen: isOpen) { withAnimation(Motion.emphasized) { isOpen = true } }
            LaunchKey(title: "Dictate", isOpen: false) {}.disabled(true)
            Button("Back") { withAnimation(Motion.emphasized) { isOpen = false } }
        }
        .padding(Spacing.large)
        .background(Palette.layer2)
    }
#endif
