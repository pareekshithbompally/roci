import AppKit

/// The last stop of a window's responder chain: a character or a paste nothing else there took goes into `field`.
final class TypingCatcher: NSResponder, NSUserInterfaceValidations {
    private weak var field: NSTextView?
    /// Off while the field can't be typed in.
    var isOn = false

    init(field: NSTextView) {
        self.field = field
        super.init()
    }

    required init?(coder: NSCoder) { nil }

    /// Stands right behind `window` in its chain.
    func join(_ window: NSWindow) {
        nextResponder = window.nextResponder
        window.nextResponder = self
    }

    /// Closes the chain over its own place; the chain holds no reference that would do it.
    func leave(_ window: NSWindow) {
        var responder: NSResponder? = window
        while let current = responder, current.nextResponder !== self { responder = current.nextResponder }
        responder?.nextResponder = nextResponder
        nextResponder = nil
    }

    override func keyDown(with event: NSEvent) {
        guard Self.isTyped(event), let field = takeKeyboard() else { return super.keyDown(with: event) }
        // The field's own typing from the first key on, so input methods and dead keys start there.
        field.keyDown(with: event)
    }

    @objc func paste(_ sender: Any?) {
        takeKeyboard()?.paste(sender)
    }

    func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool { canType }

    /// The one behind `window`; none where no field catches its typing.
    static func find(in window: NSWindow) -> TypingCatcher? {
        var responder = window.nextResponder
        while let current = responder {
            if let catcher = current as? TypingCatcher { return catcher }
            responder = current.nextResponder
        }
        return nil
    }

    /// The window has the keyboard, and the field can be typed in.
    var canType: Bool {
        guard isOn, let window = field?.window else { return false }
        return window.isKeyWindow && window.attachedSheet == nil
    }

    private func takeKeyboard() -> NSTextView? {
        guard canType, let field, field.window?.makeFirstResponder(field) == true else { return nil }
        return field
    }

    /// A letter, number or symbol, or the dead key that starts one: never a space, an arrow or a shortcut.
    static func isTyped(_ event: NSEvent) -> Bool {
        guard event.modifierFlags.isDisjoint(with: [.command, .control]) else { return false }
        // A dead key has no characters of its own yet.
        let typed = event.characters.flatMap { $0.isEmpty ? nil : $0 } ?? event.charactersIgnoringModifiers
        guard let first = typed?.unicodeScalars.first else { return false }
        return switch first.properties.generalCategory {
        // Function and arrow keys are private-use characters.
        case .control, .privateUse, .spaceSeparator, .lineSeparator, .paragraphSeparator: false
        default: true
        }
    }
}
