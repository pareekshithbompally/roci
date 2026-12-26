#if os(iOS)
    import SwiftUI
    import UIKit

    /// `TokenField`'s text view, which scrolls itself once its text is taller than it may be.
    struct TokenFieldHost: UIViewRepresentable {
        @Binding var text: TokenText
        @Binding var word: TypedWord?
        @Binding var isFocused: Bool
        let editor: TokenEditor
        /// The Mac's: on the iPhone nothing is typed until a field has the keyboard.
        let catchesTyping: Bool
        let onClick: () -> Void
        let onKey: (TokenFieldKey) -> Bool
        let menu: (TextToken, @escaping @MainActor () -> Void) -> [MenuEntry]

        func makeUIView(context: Context) -> TokenTextView { TokenTextView.make() }

        func updateUIView(_ view: TokenTextView, context: Context) {
            editor.view = view
            view.onChange = { if $0 != text { text = $0 } }
            view.onWord = { if $0 != word { word = $0 } }
            view.onFocus = { if $0 != isFocused { isFocused = $0 } }
            view.onClick = onClick
            view.onKey = onKey
            view.tokenMenu = menu
            view.take(text)
            moveFocus(of: view)
        }

        func sizeThatFits(_ proposal: ProposedViewSize, uiView: TokenTextView, context: Context) -> CGSize? {
            guard let width = proposal.width, width.isFinite else { return nil }
            return CGSize(width: width, height: TokenWords.height(of: uiView.textStorage, fitting: width))
        }

        private func moveFocus(of view: TokenTextView) {
            guard view.window != nil else {
                view.focusesOnAppear = isFocused
                return
            }
            if isFocused, !view.isFirstResponder { view.becomeFirstResponder() }
            if !isFocused, view.isFirstResponder { view.resignFirstResponder() }
        }
    }
#endif
