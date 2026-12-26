#if os(macOS)
    import AppKit

    /// The system's text view for words that are only read: a paste goes on to the window's field that catches it.
    class ReadingTextView: NSTextView {
        override func paste(_ sender: Any?) { catcher?.paste(sender) }

        override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
            guard item.action == #selector(paste(_:)) else { return super.validateUserInterfaceItem(item) }
            return catcher?.canType == true
        }

        private var catcher: TypingCatcher? { window.flatMap { TypingCatcher.find(in: $0) } }
    }
#endif
