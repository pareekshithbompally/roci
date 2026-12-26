#if os(iOS)
    import SwiftUI

    /// The iPhone's one bottom sheet: half the screen first, then all of it, its rows opening their own pages inside it.
    public struct BottomSheet<Content: View>: View {
        private let title: String
        private let content: Content
        @Environment(\.dismiss) private var dismiss

        public init(_ title: String, @ViewBuilder content: () -> Content) {
            self.title = title
            self.content = content()
        }

        public var body: some View {
            NavigationStack {
                Page(title: title) { content }
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .topBarTrailing) { Button(role: .close) { dismiss() } }
                    }
            }
            .tint(Palette.primaryText)
            .presentationDetents([.medium, .large])
            .presentationDragIndicator(.visible)
        }
    }

    extension View {
        /// Shows `content` in the bottom sheet; `onDismiss` runs once it is gone, so what follows it can show.
        public func bottomSheet<Content: View>(
            _ title: String, isPresented: Binding<Bool>, onDismiss: (() -> Void)? = nil,
            @ViewBuilder content: @escaping () -> Content
        ) -> some View {
            sheet(isPresented: isPresented, onDismiss: onDismiss) { BottomSheet(title, content: content) }
        }
    }

    #Preview("Bottom sheet") {
        BottomSheet("Activity") {
            List {
                NavigationLink("Thought") { Text("Comparing the two meetings.") }
                NavigationLink("Searched meetings") { Text("3 meetings") }
            }
        }
    }
#endif
