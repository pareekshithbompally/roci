import AppKit

/// The AppKit view behind a SwiftUI view, held by reference: set while the view is made (state can't change then).
@MainActor final class AnchoredView {
    weak var view: NSView?
}
