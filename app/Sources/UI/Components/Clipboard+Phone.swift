#if os(iOS)
    import UIKit

    /// The system clipboard: the one way the app copies text and files.
    public enum Clipboard {
        /// The file at `url` (it pastes as the file, or its picture where pictures go).
        public static func copy(file url: URL) {
            guard let file = NSItemProvider(contentsOf: url) else { return }
            UIPasteboard.general.itemProviders = [file]
        }

        public static func copy(_ text: String) {
            UIPasteboard.general.string = text
        }
    }
#endif
