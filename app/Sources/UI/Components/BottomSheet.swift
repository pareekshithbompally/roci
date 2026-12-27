#if os(iOS)
    import SwiftUI

    /// The iPhone's one bottom sheet, its rows opening their own pages inside it: half the screen, all of it pulled up.
    /// Never fitted to what it holds, which is only measured once the sheet is on its way up, so it would jump.
    public struct BottomSheet<Content: View>: View {
        private let title: String
        private let showsClose: Bool
        private let content: Content
        @Environment(\.dismiss) private var dismiss

        /// `showsClose`: false while what it holds has its own way out.
        public init(
            _ title: String, showsClose: Bool = true, @ViewBuilder content: () -> Content
        ) {
            self.title = title
            self.showsClose = showsClose
            self.content = content()
        }

        public var body: some View {
            NavigationStack {
                Page(title: title) { content }
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        if showsClose {
                            ToolbarItem(placement: .topBarTrailing) { Button(role: .close) { dismiss() } }
                        }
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
            _ title: String, showsClose: Bool = true, isPresented: Binding<Bool>,
            onDismiss: (() -> Void)? = nil, @ViewBuilder content: @escaping () -> Content
        ) -> some View {
            sheet(isPresented: isPresented, onDismiss: onDismiss) {
                BottomSheet(title, showsClose: showsClose, content: content)
            }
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
