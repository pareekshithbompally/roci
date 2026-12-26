#if os(iOS)
    import SwiftUI
    import UIKit

    struct ClickAreaPart: UIViewRepresentable {
        let area: ClickArea

        func makeUIView(context: Context) -> UIView {
            let view = UIView()
            view.isUserInteractionEnabled = false
            area.views.add(view)
            return view
        }

        func updateUIView(_ view: UIView, context: Context) {}
    }

    struct OutsideClicks: UIViewRepresentable {
        let area: ClickArea
        let action: @MainActor () -> Void

        func makeUIView(context: Context) -> OutsideTapView { OutsideTapView() }

        func updateUIView(_ view: OutsideTapView, context: Context) {
            view.onTap = { [area, action] tap in
                let isInside = area.views.allObjects.contains { $0.bounds.contains(tap.location(in: $0)) }
                if !isInside { action() }
            }
        }

        static func dismantleUIView(_ view: OutsideTapView, coordinator: ()) { view.stop() }
    }

    /// Watches its window's taps for as long as it is in one; each tap still does what it does.
    final class OutsideTapView: UIView, UIGestureRecognizerDelegate {
        var onTap: (UITapGestureRecognizer) -> Void = { _ in }
        private lazy var tap = UITapGestureRecognizer(target: self, action: #selector(takeTap))

        override func didMoveToWindow() {
            super.didMoveToWindow()
            stop()
            guard let window else { return }
            isUserInteractionEnabled = false
            tap.cancelsTouchesInView = false
            tap.delegate = self
            window.addGestureRecognizer(tap)
        }

        func stop() { tap.view?.removeGestureRecognizer(tap) }

        @objc private func takeTap(_ tap: UITapGestureRecognizer) { onTap(tap) }

        func gestureRecognizer(
            _ gesture: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
        ) -> Bool { true }
    }
#endif
