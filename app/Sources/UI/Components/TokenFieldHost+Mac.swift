#if os(macOS)
    import AppKit
    import SwiftUI

    /// `TokenField`'s text view, in a scroll view as every AppKit text is.
    struct TokenFieldHost: NSViewRepresentable {
        @Binding var text: TokenText
        @Binding var word: TypedWord?
        @Binding var isFocused: Bool
        let editor: TokenEditor
        let catchesTyping: Bool
        let onClick: () -> Void
        let onKey: (TokenFieldKey) -> Bool
        let menu: (TextToken, @escaping @MainActor () -> Void) -> [MenuEntry]

        func makeNSView(context: Context) -> NSScrollView {
            let scroll = NSScrollView()
            scroll.drawsBackground = false
            scroll.hasVerticalScroller = true
            scroll.autohidesScrollers = true
            scroll.documentView = TokenTextView.make()
            return scroll
        }

        func updateNSView(_ scroll: NSScrollView, context: Context) {
            guard let view = scroll.documentView as? TokenTextView else { return }
            editor.view = view
            view.onChange = { if $0 != text { text = $0 } }
            view.onWord = { if $0 != word { word = $0 } }
            view.onFocus = { if $0 != isFocused { isFocused = $0 } }
            view.onClick = onClick
            view.onKey = onKey
            view.catcher.isOn = catchesTyping
            view.tokenMenu = menu
            view.take(text)
            moveFocus(of: view)
        }

        func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSScrollView, context: Context) -> CGSize? {
            guard let view = nsView.documentView as? TokenTextView, let width = proposal.width, width.isFinite else {
                return nil
            }
            return CGSize(width: width, height: TokenWords.height(of: view.attributedString(), fitting: width))
        }

        private func moveFocus(of view: TokenTextView) {
            guard let window = view.window else {
                view.focusesOnAppear = isFocused
                return
            }
            let hasKeys = window.firstResponder === view
            if isFocused, !hasKeys { window.makeFirstResponder(view) }
            if !isFocused, hasKeys { window.makeFirstResponder(nil) }
        }
    }
#endif
