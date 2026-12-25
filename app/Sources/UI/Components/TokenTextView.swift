import AppKit

/// A key a `TokenField`'s owner may take before the text does.
public enum TokenFieldKey: Sendable {
    case up, down, left, right
    /// Return.
    case accept
    /// Tab.
    case complete
    /// Esc.
    case cancel
}

/// A token as the text holds it: one attachment character.
private final class TokenAttachment: NSTextAttachment {
    let token: TextToken

    @MainActor init(_ token: TextToken) {
        self.token = token
        super.init(data: nil, ofType: nil)
        let drawn = TokenDrawing(token)
        image = drawn.makeImage()
        // Exactly the line's own height, so a token never moves the lines.
        bounds = CGRect(origin: CGPoint(x: .zero, y: -TokenDrawing.descent), size: drawn.size)
    }

    required init?(coder: NSCoder) { nil }
}

/// The text view under `TokenField`: the system's own typing, with tokens in it.
final class TokenTextView: NSTextView, NSTextViewDelegate {
    var onChange: (TokenText) -> Void = { _ in }
    var onWord: (TypedWord?) -> Void = { _ in }
    var onFocus: (Bool) -> Void = { _ in }
    /// Whether the owner took the key.
    var onKey: (TokenFieldKey) -> Bool = { _ in false }
    /// A click put the caret in the text.
    var onClick: () -> Void = {}
    /// What a clicked token's menu offers, given how to take it out.
    var tokenMenu: (TextToken, _ remove: @escaping @MainActor () -> Void) -> [MenuEntry] = { _, _ in [] }
    /// Asked to take the keys before it was in a window.
    var focusesOnAppear = false
    /// Takes what is typed in its window while nothing there has the keyboard.
    private(set) lazy var catcher = TypingCatcher(field: self)
    /// Text from the owner is going in: it is told nothing until that is done.
    private var isTaking = false

    static func make() -> TokenTextView {
        let view = TokenTextView(usingTextLayoutManager: true)
        view.delegate = view
        view.drawsBackground = false
        view.textContainerInset = .zero
        view.textContainer?.lineFragmentPadding = 0
        view.textContainer?.widthTracksTextView = true
        view.isVerticallyResizable = true
        view.autoresizingMask = .width
        view.maxSize = CGSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        // Rich only so it can hold tokens: nothing else rich gets in.
        view.isRichText = true
        view.importsGraphics = false
        view.usesFontPanel = false
        view.allowsUndo = true
        view.isContinuousSpellCheckingEnabled = true
        view.isAutomaticSpellingCorrectionEnabled = NSSpellChecker.isAutomaticSpellingCorrectionEnabled
        view.isAutomaticQuoteSubstitutionEnabled = NSSpellChecker.isAutomaticQuoteSubstitutionEnabled
        view.typingAttributes = proseAttributes
        return view
    }

    /// The composer's prose, as SwiftUI sets it.
    private static var proseAttributes: [NSAttributedString.Key: Any] {
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineSpacing = Typography.proseLineSpacing
        return [
            .font: Typography.appKitProse, .foregroundColor: Palette.appKitText, .kern: Typography.tracking,
            .paragraphStyle: paragraph,
        ]
    }

    /// How tall `lines` lines of its prose are.
    static func height(ofLines lines: Int) -> CGFloat {
        let font = Typography.appKitProse
        let line = (font.ascender - font.descender + font.leading).rounded(.up)
        return CGFloat(lines) * (line + Typography.proseLineSpacing) - Typography.proseLineSpacing
    }

    // MARK: Its text

    var value: TokenText { read(NSRange(location: 0, length: textLength)) }

    private var textLength: Int { (string as NSString).length }

    private func read(_ range: NSRange) -> TokenText {
        var pieces: [TokenText.Piece] = []
        attributedString().enumerateAttribute(.attachment, in: range) { found, run, _ in
            if let attachment = found as? TokenAttachment {
                pieces.append(.token(attachment.token))
            } else {
                pieces.append(.text((string as NSString).substring(with: run)))
            }
        }
        return TokenText(pieces)
    }

    /// Shows the owner's text when it isn't what is here already, the caret at its end.
    func take(_ text: TokenText) {
        guard text != value else { return }
        isTaking = true
        replace(NSRange(location: 0, length: textLength), with: text)
        isTaking = false
        // The owner is in the middle of its own update: the word follows once that is over.
        Task { [weak self] in self?.reportWord() }
    }

    /// Puts `text` in place of `range`, as one step ⌘Z takes back, the caret after it.
    func replace(_ range: NSRange, with text: TokenText) {
        let words = NSMutableAttributedString()
        for piece in text.pieces { words.append(Self.draw(piece)) }
        guard shouldChangeText(in: range, replacementString: words.string) else { return }
        textStorage?.replaceCharacters(in: range, with: words)
        didChangeText()
        setSelectedRange(NSRange(location: range.location + words.length, length: 0))
        breakUndoCoalescing()
    }

    /// Types `trigger` at the caret as the start of a word.
    func start(_ trigger: Character) {
        window?.makeFirstResponder(self)
        let caret = selectedRange()
        let before = (string as NSString).substring(to: caret.location)
        let needsSpace = before.last?.isWhitespace == false
        replace(caret, with: TokenText((needsSpace ? " " : "") + String(trigger)))
    }

    /// Puts `token` in place of `range` with a space after it, unless what follows needs none.
    func insert(_ token: TextToken, replacing range: NSRange) {
        let rest = (string as NSString).substring(from: NSMaxRange(range))
        let needsSpace = rest.first.map { !$0.isWhitespace && !$0.isPunctuation } ?? true
        replace(range, with: TokenText([.token(token)] + (needsSpace ? [.text(" ")] : [])))
        // Past the space already there, to go on typing.
        if rest.first == " " { moveRight(nil) }
    }

    static func draw(_ piece: TokenText.Piece) -> NSAttributedString {
        switch piece {
        case .text(let text): return NSAttributedString(string: text, attributes: proseAttributes)
        case .token(let token):
            let drawn = NSMutableAttributedString(attachment: TokenAttachment(token))
            let whole = NSRange(location: 0, length: drawn.length)
            drawn.addAttributes(proseAttributes, range: whole)
            drawn.addAttributes([.cursor: NSCursor.arrow, .toolTip: token.note ?? token.title], range: whole)
            return drawn
        }
    }

    // MARK: Telling the owner

    func textDidChange(_ notification: Notification) {
        guard !isTaking else { return }
        onChange(value)
        reportWord()
    }

    func textViewDidChangeSelection(_ notification: Notification) {
        // Words typed after a token are plain words.
        typingAttributes = Self.proseAttributes
        guard !isTaking else { return }
        reportWord()
    }

    private func reportWord() {
        let caret = selectedRange()
        guard caret.length == 0, !hasMarkedText() else { return onWord(nil) }
        onWord(TypedWord.find(in: string, caret: caret.location))
    }

    override func becomeFirstResponder() -> Bool {
        let becomes = super.becomeFirstResponder()
        if becomes { onFocus(true) }
        return becomes
    }

    override func resignFirstResponder() -> Bool {
        let resigns = super.resignFirstResponder()
        if resigns { onFocus(false) }
        return resigns
    }

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        super.viewWillMove(toWindow: newWindow)
        window.map(catcher.leave)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        window.map(catcher.join)
        guard focusesOnAppear, let window else { return }
        focusesOnAppear = false
        window.makeFirstResponder(self)
    }

    // MARK: Keys

    override func doCommand(by selector: Selector) {
        if let key = Self.keys[selector], !hasMarkedText(), !isNewLine(key), onKey(key) { return }
        switch selector {
        // Tab leaves the field, as it leaves any other.
        case #selector(insertTab(_:)): window?.selectNextKeyView(self)
        case #selector(insertBacktab(_:)): window?.selectPreviousKeyView(self)
        default: super.doCommand(by: selector)
        }
    }

    /// Shift-Return is always a new line.
    private func isNewLine(_ key: TokenFieldKey) -> Bool {
        key == .accept && NSApp.currentEvent?.modifierFlags.contains(.shift) == true
    }

    private static let keys: [Selector: TokenFieldKey] = [
        #selector(moveUp(_:)): .up, #selector(moveDown(_:)): .down, #selector(moveLeft(_:)): .left,
        #selector(moveRight(_:)): .right, #selector(insertNewline(_:)): .accept, #selector(insertTab(_:)): .complete,
        #selector(cancelOperation(_:)): .cancel,
    ]

    // MARK: Clicks

    override func mouseDown(with event: NSEvent) {
        let point = convert(event.locationInWindow, from: nil)
        guard let hit = findToken(at: point) else {
            super.mouseDown(with: event)
            return onClick()
        }
        let entries = tokenMenu(hit.token) { [weak self] in self?.replace(hit.range, with: TokenText()) }
        NativeMenu { entries }.open(at: hit.rect, in: self)
    }

    private func findToken(at point: CGPoint) -> (token: TextToken, range: NSRange, rect: CGRect)? {
        let near = characterIndexForInsertion(at: point)
        for index in [near - 1, near] where index >= 0 && index < textLength {
            let found = attributedString().attribute(.attachment, at: index, effectiveRange: nil) as? TokenAttachment
            let range = NSRange(location: index, length: 1)
            guard let found, let rect = lines(of: range).first else { continue }
            if rect.contains(point) { return (found.token, range, rect) }
        }
        return nil
    }

    // MARK: Copy, paste and drag

    /// Tokens as this field reads them back; everywhere else a copy is its words.
    static let tokensType = NSPasteboard.PasteboardType("app.text.tokens")

    override var writablePasteboardTypes: [NSPasteboard.PasteboardType] { [Self.tokensType, .string] }
    override var readablePasteboardTypes: [NSPasteboard.PasteboardType] { [Self.tokensType, .string] }
    /// Files aren't text: they go on to the owner's own drop.
    override var acceptableDragTypes: [NSPasteboard.PasteboardType] { readablePasteboardTypes }

    override func writeSelection(to board: NSPasteboard, type: NSPasteboard.PasteboardType) -> Bool {
        let selected = read(selectedRange())
        guard type == Self.tokensType else { return board.setString(selected.plain, forType: type) }
        guard let data = try? JSONEncoder().encode(selected) else { return false }
        return board.setData(data, forType: type)
    }

    override func readSelection(from board: NSPasteboard, type: NSPasteboard.PasteboardType) -> Bool {
        let tokens = type == Self.tokensType ? board.data(forType: type) : nil
        let copied = tokens.flatMap { try? JSONDecoder().decode(TokenText.self, from: $0) }
        guard let text = copied ?? board.string(forType: .string).map({ TokenText($0) }) else { return false }
        replace(selectedRange(), with: text)
        return true
    }
}

/// A token's look: its symbol and title on a quiet rounded ground, as high as a line of prose.
private struct TokenDrawing {
    private let symbol: String
    private let title: NSAttributedString
    private let titleWidth: CGFloat
    let size: CGSize

    init(_ token: TextToken) {
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineBreakMode = .byTruncatingMiddle
        let font = Typography.appKitProse
        symbol = token.systemImage
        title = NSAttributedString(
            string: token.title,
            attributes: [
                .font: font, .foregroundColor: Palette.appKitText, .kern: Typography.tracking,
                .paragraphStyle: paragraph,
            ])
        titleWidth = min(title.size().width.rounded(.up), Layout.chipMaxWidth)
        size = CGSize(
            width: Self.titleStart + titleWidth + Spacing.compact,
            height: font.ascender.rounded(.up) + Self.descent)
    }

    /// Below the baseline, in whole points as the line has it, so the title sits on the line's own baseline.
    static let descent = -Typography.appKitProse.descender.rounded(.down)
    private static let titleStart = Spacing.xSmall + IconSize.small + Spacing.hairline

    /// Drawn each time it shows, so it follows light and dark.
    func makeImage() -> NSImage {
        let image = NSImage(size: size, flipped: false) { bounds in
            draw(in: bounds)
            return true
        }
        image.cacheMode = .never
        image.accessibilityDescription = title.string
        return image
    }

    private func draw(in bounds: CGRect) {
        Palette.appKit(Palette.pressed).setFill()
        NSBezierPath(roundedRect: bounds, xRadius: Radius.small, yRadius: Radius.small).fill()
        drawSymbol(in: CGRect(x: Spacing.xSmall, y: .zero, width: IconSize.small, height: bounds.height))
        let start = CGPoint(x: Self.titleStart, y: Self.descent)
        title.draw(with: CGRect(origin: start, size: CGSize(width: titleWidth, height: bounds.height)))
    }

    private func drawSymbol(in column: CGRect) {
        let look = NSImage.SymbolConfiguration(textStyle: .callout)
            .applying(NSImage.SymbolConfiguration(paletteColors: [Palette.appKitSecondaryText]))
        let named = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
        guard let glyph = named?.withSymbolConfiguration(look) else { return }
        let corner = CGPoint(x: column.midX - glyph.size.width / 2, y: column.midY - glyph.size.height / 2)
        glyph.draw(in: CGRect(origin: corner, size: glyph.size))
    }
}
