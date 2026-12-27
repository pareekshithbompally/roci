#if os(iOS)
    import SwiftUI
    import UIKit

    /// The system search field (magnifier, clear button); Return, Esc and taking the keys are the owner's when it asks.
    public struct SearchField: UIViewRepresentable {
        @Binding private var text: String
        private let prompt: String
        private let focusesOnAppear: Bool
        private let hasGround: Bool
        private let onSubmit: (() -> Void)?
        private let onCancel: (() -> Void)?

        /// `hasGround`: false where it stands on a ground already, as in a `SearchBar`.
        public init(
            _ prompt: String, text: Binding<String>, focusesOnAppear: Bool = false, hasGround: Bool = true,
            onSubmit: (() -> Void)? = nil, onCancel: (() -> Void)? = nil
        ) {
            self.prompt = prompt
            _text = text
            self.focusesOnAppear = focusesOnAppear
            self.hasGround = hasGround
            self.onSubmit = onSubmit
            self.onCancel = onCancel
        }

        public func makeUIView(context: Context) -> UISearchTextField {
            let field = FocusingSearchField()
            field.focusesOnAppear = focusesOnAppear
            field.placeholder = prompt
            if !hasGround { field.borderStyle = .none }
            field.font = .preferredFont(forTextStyle: .body)
            field.adjustsFontForContentSizeCategory = true
            field.returnKeyType = .search
            field.setContentHuggingPriority(.defaultLow, for: .horizontal)
            // One line tall: without its border the field would take all the height it is offered.
            field.setContentHuggingPriority(.required, for: .vertical)
            field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
            field.delegate = context.coordinator
            field.addTarget(context.coordinator, action: #selector(Coordinator.takeText), for: .editingChanged)
            return field
        }

        public func updateUIView(_ field: UISearchTextField, context: Context) {
            if field.text != text { field.text = text }
            context.coordinator.text = $text
            context.coordinator.onSubmit = onSubmit
            (field as? FocusingSearchField)?.onCancel = onCancel
        }

        public func makeCoordinator() -> Coordinator { Coordinator(text: $text) }

        /// Hands the field's words back as they are typed.
        public final class Coordinator: NSObject, UITextFieldDelegate {
            var text: Binding<String>
            var onSubmit: (() -> Void)?

            init(text: Binding<String>) {
                self.text = text
            }

            @objc func takeText(_ field: UITextField) { text.wrappedValue = field.text ?? "" }

            /// Search goes to the owner when it asked for it; else it puts the keyboard away.
            public func textFieldShouldReturn(_ field: UITextField) -> Bool {
                if let onSubmit { onSubmit() } else { field.resignFirstResponder() }
                return false
            }
        }
    }

    /// A search field that takes the keys once it is in a window, when asked to.
    private final class FocusingSearchField: UISearchTextField {
        var focusesOnAppear = false
        var onCancel: (() -> Void)?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            guard focusesOnAppear, window != nil else { return }
            // Once the update under way is over, as `TokenTextView.settleKeyboard`.
            Task { [weak self] in
                guard let self, window != nil else { return }
                becomeFirstResponder()
            }
        }

        /// Esc, on a keyboard joined to the iPhone.
        override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
            guard let onCancel, presses.first?.key?.keyCode == .keyboardEscape else {
                return super.pressesBegan(presses, with: event)
            }
            onCancel()
        }
    }
#endif
