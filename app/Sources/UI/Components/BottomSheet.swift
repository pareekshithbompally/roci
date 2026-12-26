#if os(iOS)
    import SwiftUI

    /// How tall a bottom sheet opens; pulled up, each fills the screen.
    public enum SheetHeight: Sendable {
        /// As tall as what it holds, which must be one list or scroll view.
        case content
        /// Half the screen: its rows open pages of their own, or what it holds grows.
        case half
    }

    /// The iPhone's one bottom sheet, its rows opening their own pages inside it.
    public struct BottomSheet<Content: View>: View {
        private let title: String
        private let height: SheetHeight
        private let showsClose: Bool
        private let content: Content
        /// The height it opens at, and the one it stands at now.
        @State private var resting = PresentationDetent.medium
        @State private var standing = PresentationDetent.medium
        @Environment(\.dismiss) private var dismiss

        /// `showsClose`: false while what it holds has its own way out.
        public init(
            _ title: String, height: SheetHeight = .content, showsClose: Bool = true,
            @ViewBuilder content: () -> Content
        ) {
            self.title = title
            self.height = height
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
                    .onScrollGeometryChange(for: CGFloat.self) {
                        ($0.contentSize.height + $0.contentInsets.top).rounded(.up)
                    } action: { _, tall in
                        fit(tall)
                    }
            }
            .tint(Palette.primaryText)
            .presentationDetents([resting, .large], selection: $standing)
            .presentationDragIndicator(.visible)
        }

        /// Follows what it holds, unless the reader has pulled it up.
        private func fit(_ tall: CGFloat) {
            guard height == .content, tall > .zero else { return }
            let fitted = PresentationDetent.height(tall)
            guard fitted != resting else { return }
            if standing == resting { standing = fitted }
            resting = fitted
        }
    }

    extension View {
        /// Shows `content` in the bottom sheet; `onDismiss` runs once it is gone, so what follows it can show.
        public func bottomSheet<Content: View>(
            _ title: String, height: SheetHeight = .content, showsClose: Bool = true, isPresented: Binding<Bool>,
            onDismiss: (() -> Void)? = nil, @ViewBuilder content: @escaping () -> Content
        ) -> some View {
            sheet(isPresented: isPresented, onDismiss: onDismiss) {
                BottomSheet(title, height: height, showsClose: showsClose, content: content)
            }
        }
    }

    #Preview("Bottom sheet") {
        BottomSheet("Activity", height: .half) {
            List {
                NavigationLink("Thought") { Text("Comparing the two meetings.") }
                NavigationLink("Searched meetings") { Text("3 meetings") }
            }
        }
    }
#endif
