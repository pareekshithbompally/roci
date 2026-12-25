import AppKit

/// The system's text view for words that are only read: typing and pasting go on to the window's field that catches them.
class ReadingTextView: NSTextView {
    override func keyDown(with event: NSEvent) {
        guard TypingCatcher.isTyped(event), let catcher, catcher.canType else { return super.keyDown(with: event) }
        catcher.keyDown(with: event)
    }

    override func paste(_ sender: Any?) { catcher?.paste(sender) }

    override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
        guard item.action == #selector(paste(_:)) else { return super.validateUserInterfaceItem(item) }
        return catcher?.canType == true
    }

    private var catcher: TypingCatcher? { window.flatMap { TypingCatcher.find(in: $0) } }
}
