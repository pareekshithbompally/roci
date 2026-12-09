import AppKit
import SwiftUI

/// Puts the AppKit view behind a SwiftUI view in `anchor`, for what places itself by it (a menu opening above a button).
struct ViewAnchor: NSViewRepresentable {
    let anchor: AnchoredView

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        anchor.view = view
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {
        anchor.view = view
    }
}
