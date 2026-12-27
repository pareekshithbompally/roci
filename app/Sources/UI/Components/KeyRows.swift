#if os(iOS)
    import SwiftUI

    /// The keyboard's four rows of keys (`KeySurface`).
    struct KeyRows: UIViewRepresentable {
        let layout: KeyLayout
        let metrics: KeyboardMetrics
        let canSwipe: Bool
        /// Weak: it holds this view.
        private(set) weak var switcher: UIInputViewController?
        let onKey: (KeyboardKey) -> Void

        func makeUIView(context: Context) -> KeySurface { KeySurface() }

        func updateUIView(_ surface: KeySurface, context: Context) {
            surface.onKey = onKey
            surface.show(layout, metrics: metrics, canSwipe: canSwipe, switcher: switcher)
        }
    }
#endif
