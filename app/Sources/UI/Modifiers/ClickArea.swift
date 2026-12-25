import AppKit
import SwiftUI

/// Views that count as one place to click, though they lie apart: a box and the list that floats off it.
@MainActor public final class ClickArea {
    fileprivate let views = NSHashTable<NSView>.weakObjects()

    public init() {}

    fileprivate func contains(_ event: NSEvent) -> Bool {
        views.allObjects.contains {
            $0.window === event.window && $0.bounds.contains($0.convert(event.locationInWindow, from: nil))
        }
    }
}

extension View {
    /// Makes this view part of `area`.
    public func clickArea(_ area: ClickArea) -> some View {
        background { ClickAreaPart(area: area) }
    }

    /// While `isActive`, runs `action` on a click in this window outside `area`; the click still does what it does.
    public func onClick(outside area: ClickArea, isActive: Bool, perform action: @escaping @MainActor () -> Void)
        -> some View
    {
        background { if isActive { OutsideClicks(area: area, action: action) } }
    }
}

private struct ClickAreaPart: NSViewRepresentable {
    let area: ClickArea

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        area.views.add(view)
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {}
}

private struct OutsideClicks: NSViewRepresentable {
    let area: ClickArea
    let action: @MainActor () -> Void

    func makeNSView(context: Context) -> OutsideClickView { OutsideClickView() }

    func updateNSView(_ view: OutsideClickView, context: Context) {
        view.onClick = { [area, action] in if !area.contains($0) { action() } }
    }
}

/// Watches its window's clicks for as long as it is in one.
private final class OutsideClickView: NSView {
    var onClick: (NSEvent) -> Void = { _ in }
    private var monitor: Any?

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        monitor.map(NSEvent.removeMonitor)
        monitor = nil
        guard window != nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] event in
            if let self, event.window === window { onClick(event) }
            return event
        }
    }
}
