import SwiftUI

extension View {
    /// A menu whose switches keep it open, which SwiftUI's own menu can't do on the Mac: rows in the system's popover.
    public func menuPopover<Rows: View>(
        isPresented: Binding<Bool>, arrowEdge: Edge, width: CGFloat = Layout.menuMaxWidth,
        @ViewBuilder rows: @escaping () -> Rows
    ) -> some View {
        anchoredPopover(isPresented: isPresented, arrowEdge: arrowEdge) {
            CappedScroll(maxHeight: Layout.menuMaxHeight) {
                VStack(alignment: .leading, spacing: .zero, content: rows).padding(Spacing.small)
            }
            .frame(width: width)
        }
    }
}
