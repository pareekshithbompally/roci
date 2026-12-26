#if os(macOS)
    import AppKit
    import SwiftUI

    extension ClickArea {
        fileprivate func contains(_ event: NSEvent) -> Bool {
            views.allObjects.contains {
                $0.window === event.window && $0.bounds.contains($0.convert(event.locationInWindow, from: nil))
            }
        }
    }

    struct ClickAreaPart: NSViewRepresentable {
        let area: ClickArea

        func makeNSView(context: Context) -> NSView {
            let view = NSView()
            area.views.add(view)
            return view
        }

        func updateNSView(_ view: NSView, context: Context) {}
    }

    struct OutsideClicks: NSViewRepresentable {
        let area: ClickArea
        let action: @MainActor () -> Void

        func makeNSView(context: Context) -> OutsideClickView { OutsideClickView() }

        func updateNSView(_ view: OutsideClickView, context: Context) {
            view.onClick = { [area, action] in if !area.contains($0) { action() } }
        }
    }

    /// Watches its window's clicks for as long as it is in one.
    final class OutsideClickView: NSView {
        var onClick: (NSEvent) -> Void = { _ in }
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            monitor.map(NSEvent.removeMonitor)
            monitor = nil
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) {
                [weak self] event in
                if let self, event.window === window { onClick(event) }
                return event
            }
        }
    }
#endif
