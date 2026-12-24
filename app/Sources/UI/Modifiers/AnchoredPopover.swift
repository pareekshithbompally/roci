import SwiftUI

/// The kit's one popover: SwiftUI's own, inside a modifier of ours.
public struct AnchoredPopover<Panel: View>: ViewModifier {
    @Binding var isPresented: Bool
    let anchor: PopoverAttachmentAnchor
    let arrowEdge: Edge
    let panel: () -> Panel

    public func body(content: Content) -> some View {
        content.popover(
            isPresented: $isPresented, attachmentAnchor: anchor, arrowEdge: arrowEdge, content: panel)
    }
}

extension View {
    /// A popover from this view, or `anchor` in it, pointing out of `arrowEdge`: the kit's popovers use it, never `.popover` itself.
    func anchoredPopover<Panel: View>(
        isPresented: Binding<Bool>, anchor: PopoverAttachmentAnchor = .rect(.bounds), arrowEdge: Edge,
        @ViewBuilder panel: @escaping () -> Panel
    ) -> ModifiedContent<Self, AnchoredPopover<Panel>> {
        modifier(AnchoredPopover(isPresented: isPresented, anchor: anchor, arrowEdge: arrowEdge, panel: panel))
    }
}
