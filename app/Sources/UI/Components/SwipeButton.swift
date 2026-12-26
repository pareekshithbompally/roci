#if os(iOS)
    import SwiftUI

    /// A button behind a list row, on a colour of its own: the app's black or white tint would paint it too.
    public struct SwipeButton: View {
        public enum Look: Sendable {
            /// Red, with no destructive role: a question follows, and the role would take the row away before its answer.
            case delete
            case plain
        }

        private let title: String
        private let systemImage: String
        private let look: Look
        private let action: () -> Void

        public init(_ title: String, systemImage: String, look: Look = .plain, action: @escaping () -> Void) {
            self.title = title
            self.systemImage = systemImage
            self.look = look
            self.action = action
        }

        public var body: some View {
            Button(title, systemImage: systemImage, action: action)
                .tint(look == .delete ? Palette.swipeDelete : Palette.swipePlain)
        }
    }

    #Preview("Swipe buttons") {
        List {
            Text("Swipe me").swipeActions {
                SwipeButton("Delete", systemImage: "trash", look: .delete) {}
                SwipeButton("Rename…", systemImage: "pencil") {}
            }
        }
        .tint(Palette.primaryText)
    }
#endif
