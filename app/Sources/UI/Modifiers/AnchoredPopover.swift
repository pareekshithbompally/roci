import SwiftUI

/// The kit's one popover: SwiftUI's own, inside a modifier of ours, so an optimised build never names SwiftUI's popover
/// type outside this module (Xcode 27.2's SDK leaves it out: swiftlang/swift#92850).
public struct AnchoredPopover<Panel: View>: ViewModifier {
    @Binding var isPresented: Bool
    let arrowEdge: Edge
    let panel: () -> Panel

    public func body(content: Content) -> some View {
        content.popover(isPresented: $isPresented, arrowEdge: arrowEdge, content: panel)
    }
}

extension View {
    /// A popover from this view, pointing out of `arrowEdge`: the kit's popovers use it, never `.popover` itself.
    func anchoredPopover<Panel: View>(
        isPresented: Binding<Bool>, arrowEdge: Edge, @ViewBuilder panel: @escaping () -> Panel
    ) -> ModifiedContent<Self, AnchoredPopover<Panel>> {
        modifier(AnchoredPopover(isPresented: isPresented, arrowEdge: arrowEdge, panel: panel))
    }
}
