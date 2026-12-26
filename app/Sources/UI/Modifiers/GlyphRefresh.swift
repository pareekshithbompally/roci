#if os(iOS)
    import SwiftUI

    extension View {
        /// Pull to refresh with the app's mark: it comes down with the list, holds while `refresh` runs, then flies off.
        public func glyphRefresh(_ refresh: @escaping () async -> Void) -> some View {
            modifier(GlyphRefresh(refresh: refresh))
        }
    }

    private struct GlyphRefresh: ViewModifier {
        let refresh: () async -> Void
        @State private var stage = Stage.resting
        /// How far the list is pulled past its top.
        @State private var pull: CGFloat = 0
        @Environment(\.accessibilityReduceMotion) private var reduceMotion

        private enum Stage { case resting, working, leaving }

        /// Pulled far enough: letting go refreshes.
        private var isCaught: Bool { stage == .resting && pull >= Layout.refreshPull }

        func body(content: Content) -> some View {
            content
                .contentMargins(.top, stage == .working ? Layout.refreshRoom : nil, for: .scrollContent)
                .onScrollGeometryChange(for: CGFloat.self) {
                    max(-($0.contentOffset.y + $0.contentInsets.top), .zero)
                } action: { _, now in
                    pull = now
                }
                .gesture(FingerLift { if isCaught { Task { await run() } } })
                .overlay(alignment: .top) { mark }
                .haptic(Haptic.caught, trigger: isCaught) { $1 }
                .haptic(Haptic.sent, trigger: stage) { $1 == .leaving }
                .accessibilityAction(named: Text("Refresh")) { Task { await run() } }
        }

        private var mark: some View {
            AppMark(size: Layout.refreshMark)
                .rotation3DEffect(turn, axis: Motion.Refresh.axis)
                .scaleEffect(stage == .resting ? shown : 1)
                .opacity(stage == .leaving ? 0 : stage == .working ? 1 : shown)
                .offset(y: height)
                .allowsHitTesting(false)
        }

        /// How much of the mark a pull shows.
        private var shown: CGFloat { min(pull / Layout.refreshPull, 1) }

        /// It turns about its own length as it climbs, as a rocket rolls.
        private var turn: Angle { stage == .leaving && !reduceMotion ? Motion.Refresh.roll : .zero }

        private var height: CGFloat {
            switch stage {
            case .resting: (pull - Layout.refreshMark) / 2
            case .working: (Layout.refreshRoom - Layout.refreshMark) / 2
            case .leaving: reduceMotion ? (Layout.refreshRoom - Layout.refreshMark) / 2 : -Layout.refreshClimb
            }
        }

        private func run() async {
            guard stage == .resting else { return }
            withAnimation(Motion.animation(Motion.standard, reduceMotion: reduceMotion)) { stage = .working }
            async let held: Void? = try? Task.sleep(for: Motion.Refresh.hold)
            await refresh()
            _ = await held
            withAnimation(reduceMotion ? Motion.quick : Motion.Refresh.climb) {
                stage = .leaving
            } completion: {
                stage = .resting
            }
        }
    }

    /// Says when a drag's finger lifts, beside the list's own drag: a `List` doesn't report its scroll phases.
    private struct FingerLift: UIGestureRecognizerRepresentable {
        let onLift: () -> Void

        func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
            let pan = UIPanGestureRecognizer()
            pan.delegate = context.coordinator
            return pan
        }

        func handleUIGestureRecognizerAction(_ pan: UIPanGestureRecognizer, context: Context) {
            if pan.state == .ended { onLift() }
        }

        func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

        final class Coordinator: NSObject, UIGestureRecognizerDelegate {
            func gestureRecognizer(
                _ gestureRecognizer: UIGestureRecognizer,
                shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
            ) -> Bool { true }
        }
    }

    #Preview("Glyph refresh") {
        List { Text("Pull down") }
            .glyphRefresh { try? await Task.sleep(for: Motion.Refresh.hold) }
    }
#endif
