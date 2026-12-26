#if os(iOS)
    import UIKit
    import UniformTypeIdentifiers

    /// The text view under `TokenField`: the system's own typing, with tokens in it.
    final class TokenTextView: UITextView, UITextViewDelegate, UIGestureRecognizerDelegate {
        var onChange: (TokenText) -> Void = { _ in }
        var onWord: (TypedWord?) -> Void = { _ in }
        var onFocus: (Bool) -> Void = { _ in }
        /// Whether the owner took the key (a keyboard joined to the iPhone; the screen's Return is a new line).
        var onKey: (TokenFieldKey) -> Bool = { _ in false }
        /// A tap put the caret in the text.
        var onClick: () -> Void = {}
        /// What a tapped token's menu offers, given how to take it out.
        var tokenMenu: (TextToken, _ remove: @escaping @MainActor () -> Void) -> [MenuEntry] = { _, _ in [] }
        /// Whether the owner wants the keyboard here, or the person last put it here or away.
        var wantsKeyboard = false
        private lazy var tap = UITapGestureRecognizer(target: self, action: #selector(takeTap))

        static func make() -> TokenTextView {
            let view = TokenTextView(usingTextLayoutManager: true)
            view.delegate = view
            view.backgroundColor = .clear
            view.textContainerInset = .zero
            view.textContainer.lineFragmentPadding = 0
            view.typingAttributes = TokenWords.attributes
            view.tap.delegate = view
            view.addGestureRecognizer(view.tap)
            view.redrawsTokens()
            return view
        }

        // MARK: Its text

        var value: TokenText { read(NSRange(location: 0, length: textStorage.length)) }

        private func read(_ range: NSRange) -> TokenText { TokenWords.read(textStorage, in: range) }

        /// Shows the owner's text when it isn't what is here already, the caret at its end.
        func take(_ text: TokenText) {
            guard text != value else { return }
            put(text, in: NSRange(location: 0, length: textStorage.length))
            // The owner's text is a new start: nothing typed before it comes back.
            undoManager?.removeAllActions()
            // The owner is in the middle of its own update: the word follows once that is over.
            Task { [weak self] in self?.reportWord() }
        }

        /// Puts `text` in place of `range`, as one step Undo takes back, the caret after it.
        func replace(_ range: NSRange, with text: TokenText) {
            let old = read(range)
            let new = put(text, in: range)
            undoManager?.registerUndo(withTarget: self) { $0.replace(new, with: old) }
            textViewDidChange(self)
        }

        @discardableResult private func put(_ text: TokenText, in range: NSRange) -> NSRange {
            let words = draw(text)
            textStorage.replaceCharacters(in: range, with: words)
            selectedRange = NSRange(location: range.location + words.length, length: 0)
            typingAttributes = TokenWords.attributes
            invalidateIntrinsicContentSize()
            return NSRange(location: range.location, length: words.length)
        }

        /// Types `trigger` at the caret as the start of a word.
        func start(_ trigger: Character) {
            becomeFirstResponder()
            let before = (textStorage.string as NSString).substring(to: selectedRange.location)
            let needsSpace = before.last?.isWhitespace == false
            replace(selectedRange, with: TokenText((needsSpace ? " " : "") + String(trigger)))
        }

        /// Puts `token` in place of `range` with a space after it, unless what follows needs none.
        func insert(_ token: TextToken, replacing range: NSRange) {
            let rest = (textStorage.string as NSString).substring(from: NSMaxRange(range))
            let needsSpace = rest.first.map { !$0.isWhitespace && !$0.isPunctuation } ?? true
            replace(range, with: TokenText([.token(token)] + (needsSpace ? [.text(" ")] : [])))
            // Past the space already there, to go on typing.
            if rest.first == " " { selectedRange.location += 1 }
        }

        // MARK: Telling the owner

        func textViewDidChange(_ textView: UITextView) {
            onChange(value)
            reportWord()
        }

        func textViewDidChangeSelection(_ textView: UITextView) {
            guard markedTextRange == nil else { return }
            // Words typed after a token are plain words.
            typingAttributes = TokenWords.attributes
            // The owner may be in the middle of its own update.
            Task { [weak self] in self?.reportWord() }
        }

        private func reportWord() {
            guard selectedRange.length == 0, markedTextRange == nil else { return onWord(nil) }
            onWord(TypedWord.find(in: textStorage.string, caret: selectedRange.location))
        }

        func textViewDidBeginEditing(_ textView: UITextView) {
            wantsKeyboard = true
            onFocus(true)
        }

        func textViewDidEndEditing(_ textView: UITextView) {
            wantsKeyboard = false
            onFocus(false)
        }

        /// Moves the keyboard as last wanted, once the update under way is over: inside one, UIKit asks SwiftUI's own
        /// view whether it can take the keys, and that update never ends.
        func settleKeyboard() {
            guard wantsKeyboard != isFirstResponder else { return }
            Task { [weak self] in
                guard let self, window != nil, wantsKeyboard != isFirstResponder else { return }
                if wantsKeyboard { becomeFirstResponder() } else { resignFirstResponder() }
            }
        }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            if window != nil { settleKeyboard() }
        }

        // MARK: Keys

        override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent?) {
            if let key = presses.first?.key, let taken = Self.key(key), markedTextRange == nil, onKey(taken) { return }
            super.pressesBegan(presses, with: event)
        }

        /// The key as the owner knows it; with a modifier it is the system's (Shift-Return is always a new line).
        private static func key(_ key: UIKey) -> TokenFieldKey? {
            guard key.modifierFlags.isDisjoint(with: [.shift, .command, .alternate, .control]) else { return nil }
            return keys[key.keyCode]
        }

        private static let keys: [UIKeyboardHIDUsage: TokenFieldKey] = [
            .keyboardUpArrow: .up, .keyboardDownArrow: .down, .keyboardLeftArrow: .left, .keyboardRightArrow: .right,
            .keyboardReturnOrEnter: .accept, .keypadEnter: .accept, .keyboardTab: .complete, .keyboardEscape: .cancel,
        ]

        // MARK: Taps

        @objc private func takeTap(_ tap: UITapGestureRecognizer) {
            guard let hit = findToken(at: tap.location(in: self)) else { return onClick() }
            let range = NSRange(location: hit.index, length: 1)
            let entries = tokenMenu(hit.token) { [weak self] in self?.replace(range, with: TokenText()) }
            TokenMenuAnchor.open(entries, at: hit.rect, in: self)
        }

        private func findToken(at point: CGPoint) -> (token: TextToken, index: Int, rect: CGRect)? {
            guard let (index, rect) = character(at: point),
                let found = textStorage.attribute(.attachment, at: index, effectiveRange: nil) as? TokenAttachment
            else { return nil }
            return (found.token, index, rect)
        }

        func gestureRecognizer(
            _ gesture: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
        ) -> Bool {
            gesture === tap && findToken(at: gesture.location(in: self)) == nil
        }

        /// A tap on a token opens its menu and leaves the caret and the keyboard where they are.
        func gestureRecognizer(
            _ gesture: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer
        ) -> Bool {
            gesture === tap && other is UITapGestureRecognizer && findToken(at: gesture.location(in: self)) != nil
        }

        // MARK: Copy and paste

        /// Tokens as this field reads them back; everywhere else a copy is its words.
        private static let tokensType = "app.text.tokens"

        override func copy(_ sender: Any?) {
            let selected = read(selectedRange)
            var item: [String: Any] = [UTType.utf8PlainText.identifier: selected.plain]
            if let tokens = try? JSONEncoder().encode(selected) { item[Self.tokensType] = tokens }
            UIPasteboard.general.setItems([item])
        }

        override func cut(_ sender: Any?) {
            copy(sender)
            replace(selectedRange, with: TokenText())
        }

        override func paste(_ sender: Any?) {
            let board = UIPasteboard.general
            let copied = board.data(forPasteboardType: Self.tokensType)
                .flatMap { try? JSONDecoder().decode(TokenText.self, from: $0) }
            guard let text = copied ?? board.string.map({ TokenText($0) }) else { return }
            replace(selectedRange, with: text)
        }
    }

    /// An unseen button over a tapped token, there only while the token's menu is open.
    private final class TokenMenuAnchor: UIButton {
        static func open(_ entries: [MenuEntry], at rect: CGRect, in view: UIView) {
            let anchor = TokenMenuAnchor(frame: rect)
            anchor.menu = UIMenu(entries: entries)
            anchor.showsMenuAsPrimaryAction = true
            anchor.isAccessibilityElement = false
            view.addSubview(anchor)
            anchor.performPrimaryAction()
        }

        override func contextMenuInteraction(
            _ interaction: UIContextMenuInteraction, willEndFor configuration: UIContextMenuConfiguration,
            animator: (any UIContextMenuInteractionAnimating)?
        ) {
            super.contextMenuInteraction(interaction, willEndFor: configuration, animator: animator)
            guard let animator else { return removeFromSuperview() }
            animator.addCompletion { [weak self] in self?.removeFromSuperview() }
        }
    }
#endif
