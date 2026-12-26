#if os(macOS)
    import AppKit

    /// The last stop of a window's responder chain: a character or a paste nothing else there took goes into `field`.
    /// Read-only text takes a character and drops it, so what is typed over that is caught before it gets there.
    final class TypingCatcher: NSResponder, NSUserInterfaceValidations {
        private weak var field: NSTextView?
        /// Off while the field can't be typed in.
        var isOn = false
        private var monitor: Any?

        init(field: NSTextView) {
            self.field = field
            super.init()
        }

        required init?(coder: NSCoder) { nil }

        /// Stands right behind `window` in its chain.
        func join(_ window: NSWindow) {
            nextResponder = window.nextResponder
            window.nextResponder = self
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                self?.takesOverText(event) == true ? nil : event
            }
        }

        /// Closes the chain over its own place; the chain holds no reference that would do it.
        func leave(_ window: NSWindow) {
            var responder: NSResponder? = window
            while let current = responder, current.nextResponder !== self { responder = current.nextResponder }
            responder?.nextResponder = nextResponder
            nextResponder = nil
            monitor.map(NSEvent.removeMonitor)
            monitor = nil
        }

        override func keyDown(with event: NSEvent) {
            guard Self.isTyped(event), let field = takeKeyboard() else { return super.keyDown(with: event) }
            // The field's own typing from the first key on, so input methods and dead keys start there.
            field.keyDown(with: event)
        }

        /// Whether it took `event`, typed while text that is only read has the keyboard.
        private func takesOverText(_ event: NSEvent) -> Bool {
            guard Self.isTyped(event), let window = field?.window, event.window === window,
                let reader = window.firstResponder, Self.isReadOnlyText(reader), let field = takeKeyboard()
            else { return false }
            field.keyDown(with: event)
            return true
        }

        /// Text that can be copied from, never typed or pasted in: the system's own text views, and SwiftUI's selectable text.
        static func isReadOnlyText(_ responder: NSResponder) -> Bool {
            if let text = responder as? NSTextView { return !text.isEditable }
            return responder.responds(to: #selector(NSText.copy(_:)))
                && !responder.responds(to: #selector(NSText.paste(_:)))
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
#endif
