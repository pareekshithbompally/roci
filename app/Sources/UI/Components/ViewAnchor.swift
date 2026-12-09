import AppKit
import SwiftUI

/// Hands back the AppKit view behind a SwiftUI view, for what places itself by it (a menu opening above a button).
struct ViewAnchor: NSViewRepresentable {
    let onView: (NSView) -> Void

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        onView(view)
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {}
}
