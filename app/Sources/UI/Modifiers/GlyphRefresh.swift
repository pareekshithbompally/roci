#if os(iOS)
    import SwiftUI

    extension View {
        /// Pull to refresh with the app's mark: it hangs from the list's edge, stretches with the pull, fills with copper,
        /// and is thrown off the top as the finger lets go. `isUnderLargeTitle`: the page's large title comes down too.
        public func glyphRefresh(isUnderLargeTitle: Bool = false, _ refresh: @escaping () async -> Void) -> some View {
            modifier(GlyphRefresh(isUnderLargeTitle: isUnderLargeTitle, refresh: refresh))
        }
    }

    private struct GlyphRefresh: ViewModifier {
        let isUnderLargeTitle: Bool
        let refresh: () async -> Void
        @State private var stage = Stage.held
        /// How far the list is pulled past its top.
        @State private var pull: CGFloat = 0
        @State private var isRefreshing = false
        @ScaledMetric(relativeTo: .largeTitle) private var largeTitle = Layout.largeTitle
        @Environment(\.accessibilityReduceMotion) private var reduceMotion

        /// `gone`: it has flown, and the list isn't back at its top yet.
        private enum Stage { case held, thrown, gone }

        /// Pulled far enough: letting go refreshes.
        private var isCaught: Bool { stage == .held && pull >= Layout.refreshPull }

        func body(content: Content) -> some View {
            content
                .onScrollGeometryChange(for: CGFloat.self) {
                    max(-($0.contentOffset.y + $0.contentInsets.top), .zero)
                } action: { _, now in
                    pull = now
                    if stage == .gone { settle() }
                }
                .gesture(FingerLift { if isCaught { letGo() } })
                .overlay(alignment: .top) { mark }
                .haptic(Haptic.caught, trigger: isCaught) { $1 }
                .haptic(Haptic.sent, trigger: stage) { $1 == .thrown }
                .accessibilityAction(named: Text("Refresh")) { Task { await run() } }
        }

        private var mark: some View {
            RollingMark(size: Layout.refreshMark, turn: isFlying ? Motion.Refresh.roll : .zero, fill: fill)
                .scaleEffect(shape, anchor: .bottom)
                .opacity(opacity)
                .offset(y: isFlying ? -Layout.refreshClimb : hanging)
                .allowsHitTesting(false)
        }

        private var isFlying: Bool { stage == .thrown && !reduceMotion }

        /// Where it hangs: a fixed gap over what the pull brings down, so the two move as one.
        private var hanging: CGFloat {
            pull - Layout.refreshMark - Spacing.small - (isUnderLargeTitle ? largeTitle : .zero)
        }

        /// How full of copper it is: full when letting go refreshes.
        private var fill: CGFloat { stage == .held ? min(pull / Layout.refreshPull, 1) : 1 }

        private var stretch: CGFloat {
            guard stage == .held, !reduceMotion else { return .zero }
            return min(pull / Layout.refreshFullStretch, 1) * Motion.Refresh.stretch
        }

        /// Longer with the pull, and narrower for it, as something elastic is.
        private var shape: CGSize {
            let narrowed = 1 - stretch * Motion.Refresh.narrowing
            let lengthened = 1 + stretch
            return CGSize(width: narrowed, height: lengthened)
        }

        /// It comes into view as the gap opens far enough to hold it.
        private var opacity: CGFloat {
            switch stage {
            case .held: min(max(pull / Layout.refreshMark - 1, .zero), 1)
            case .thrown: reduceMotion ? 0 : 1
            case .gone: 0
            }
        }

        /// The list springs back by itself; the mark leaves in the same moment, faster from a longer pull.
        private func letGo() {
            Task { await run() }
            let climb = Motion.Refresh.climb(force: pull / Layout.refreshPull)
            withAnimation(reduceMotion ? Motion.quick : climb) {
                stage = .thrown
            } completion: {
                stage = .gone
                settle()
            }
        }

        private func settle() {
            if pull < 1 { stage = .held }
        }

        private func run() async {
            guard !isRefreshing else { return }
            isRefreshing = true
            await refresh()
            isRefreshing = false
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
            .glyphRefresh {}
    }
#endif
