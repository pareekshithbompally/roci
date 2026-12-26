#if os(macOS)
    import AppKit
    import SwiftUI

    /// The system search field (magnifier, clear button); Return, Esc and taking the keys are the owner's when it asks.
    public struct SearchField: NSViewRepresentable {
        @Binding private var text: String
        private let prompt: String
        private let focusesOnAppear: Bool
        private let onSubmit: (() -> Void)?
        private let onCancel: (() -> Void)?

        public init(
            _ prompt: String, text: Binding<String>, focusesOnAppear: Bool = false, onSubmit: (() -> Void)? = nil,
            onCancel: (() -> Void)? = nil
        ) {
            self.prompt = prompt
            _text = text
            self.focusesOnAppear = focusesOnAppear
            self.onSubmit = onSubmit
            self.onCancel = onCancel
        }

        public func makeNSView(context: Context) -> NSSearchField {
            let field = FocusingSearchField()
            field.focusesOnAppear = focusesOnAppear
            field.placeholderString = prompt
            field.sendsSearchStringImmediately = true
            field.delegate = context.coordinator
            return field
        }

        public func updateNSView(_ field: NSSearchField, context: Context) {
            if field.stringValue != text { field.stringValue = text }
            context.coordinator.text = $text
            context.coordinator.onSubmit = onSubmit
            context.coordinator.onCancel = onCancel
        }

        public func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

        /// Hands the field's words back as they are typed.
        public final class Coordinator: NSObject, NSSearchFieldDelegate {
            var text: Binding<String>
            var onSubmit: (() -> Void)?
            var onCancel: (() -> Void)?

            init(text: Binding<String>) {
                self.text = text
            }

            public func controlTextDidChange(_ notification: Notification) {
                guard let field = notification.object as? NSSearchField else { return }
                text.wrappedValue = field.stringValue
            }

            /// Return and Esc go to the owner's actions when it gave them; else the field keeps its own.
            public func control(_ control: NSControl, textView: NSTextView, doCommandBy selector: Selector) -> Bool {
                switch selector {
                case #selector(NSResponder.insertNewline(_:)) where onSubmit != nil: onSubmit?()
                case #selector(NSResponder.cancelOperation(_:)) where onCancel != nil: onCancel?()
                default: return false
                }
                return true
            }
        }
    }

    /// A search field that takes the keys once it is in a window, when asked to.
    private final class FocusingSearchField: NSSearchField {
        var focusesOnAppear = false

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if focusesOnAppear { window?.makeFirstResponder(self) }
        }
    }

    #Preview("Search field", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewShort)) {
        @Previewable @State var text = ""
        SearchField("Search models", text: $text)
            .padding(Layout.sectionGap)
            .background(Palette.page)
    }
#endif
