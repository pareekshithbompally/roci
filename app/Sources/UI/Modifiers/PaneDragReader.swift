import AppKit
import SwiftUI

/// Reports the side pane's width as the person drags its divider; a window resize and the pane's slide say nothing.
struct PaneDragReader: NSViewRepresentable {
    let onDrag: (CGFloat) -> Void

    func makeNSView(context: Context) -> PaneDragView { PaneDragView() }

    func updateNSView(_ view: PaneDragView, context: Context) { view.onDrag = onDrag }
}

final class PaneDragView: NSView {
    var onDrag: ((CGFloat) -> Void)?

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        guard window != nil, let split = enclosingSplit else { return }
        NotificationCenter.default.addObserver(
            self, selector: #selector(splitResized), name: NSSplitView.didResizeSubviewsNotification, object: split)
    }

    private var enclosingSplit: NSSplitView? {
        sequence(first: self as NSView, next: \.superview).lazy.compactMap { $0 as? NSSplitView }.first
    }

    /// The mouse is dragging the divider: the slide and a window resize send the same notice (measured).
    private var isDragged: Bool {
        NSApp.currentEvent?.type == .leftMouseDragged && window?.inLiveResize == false
    }

    @objc private func splitResized(_ note: Notification) {
        guard isDragged, let split = note.object as? NSSplitView,
            let pane = split.arrangedSubviews.first(where: isDescendant)
        else { return }
        onDrag?(pane.frame.width)
    }
}
