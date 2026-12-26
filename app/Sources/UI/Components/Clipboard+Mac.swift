#if os(macOS)
    import AppKit

    /// The system clipboard: the one way the app copies text and files.
    public enum Clipboard {
        /// The file at `url`, as Finder copies one (it pastes as the file, or its picture where pictures go).
        public static func copy(file url: URL) {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.writeObjects([url as NSURL])
        }

        public static func copy(_ text: String) {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(text, forType: .string)
        }
    }
#endif
