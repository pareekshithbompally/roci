#if os(iOS)
    import UIKit

    /// The system clipboard: the one way the app copies text and files, each copy felt, from a menu or a swipe too.
    @MainActor public enum Clipboard {
        /// The file at `url` (it pastes as the file, or its picture where pictures go).
        public static func copy(file url: URL) {
            guard let file = NSItemProvider(contentsOf: url) else { return }
            UIPasteboard.general.itemProviders = [file]
            confirm()
        }

        public static func copy(_ text: String) {
            UIPasteboard.general.string = text
            confirm()
        }

        private static func confirm() { UINotificationFeedbackGenerator().notificationOccurred(.success) }
    }
#endif
