import AppKit
import SwiftUI

/// Changes a `TokenField`'s text at its caret from outside it, each a step ⌘Z takes back.
@MainActor public final class TokenEditor {
    fileprivate weak var view: TokenTextView?

    public init() {}

    /// Puts `token` in place of `range` (a `TypedWord`'s), the text on both sides kept.
    public func insert(_ token: TextToken, replacing range: NSRange) {
        view?.insert(token, replacing: range)
    }

    /// Types `trigger` at the caret, as the start of a word.
    public func start(_ trigger: Character) {
        view?.start(trigger)
    }
}

/// A growing text field whose sentence can hold tokens: as tall as its text, then it scrolls.
public struct TokenField: View {
    private let placeholder: String
    @Binding private var text: TokenText
    @Binding private var word: TypedWord?
    @Binding private var isFocused: Bool
    private let editor: TokenEditor
    private let catchesTyping: Bool
    private let onClick: () -> Void
    private let onKey: (TokenFieldKey) -> Bool
    private let menu: (TextToken, @escaping @MainActor () -> Void) -> [MenuEntry]

    /// `word`: the "@" or "/" word being typed; `catchesTyping`: what is typed in the window goes in it while no other
    /// field has the keyboard; `onClick`: the caret was put in the text; `onKey`: whether the owner took a key;
    /// `menu`: a clicked token's.
    public init(
        _ placeholder: String, text: Binding<TokenText>, word: Binding<TypedWord?>, isFocused: Binding<Bool>,
        editor: TokenEditor, catchesTyping: Bool = false, onClick: @escaping () -> Void = {},
        onKey: @escaping (TokenFieldKey) -> Bool,
        menu: @escaping (TextToken, _ remove: @escaping @MainActor () -> Void) -> [MenuEntry]
    ) {
        self.placeholder = placeholder
        _text = text
        _word = word
        _isFocused = isFocused
        self.editor = editor
        self.catchesTyping = catchesTyping
        self.onClick = onClick
        self.onKey = onKey
        self.menu = menu
    }

    public var body: some View {
        TokenFieldHost(
            text: $text, word: $word, isFocused: $isFocused, editor: editor, catchesTyping: catchesTyping,
            onClick: onClick, onKey: onKey, menu: menu
        )
        .accessibilityLabel(placeholder)
        .overlay(alignment: .topLeading) {
            if text.isEmpty {
                Text(verbatim: placeholder)
                    .font(Typography.prose)
                    .foregroundStyle(Palette.tertiaryText)
                    .lineLimit(1)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
    }
}

private struct TokenFieldHost: NSViewRepresentable {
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
        return CGSize(width: width, height: view.height(fitting: width))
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

extension TokenTextView {
    /// As tall as its text in `width`, from one line to `Layout.composerMaxLines`.
    fileprivate func height(fitting width: CGFloat) -> CGFloat {
        let tallest = Self.height(ofLines: Layout.composerMaxLines)
        let words = NSMutableAttributedString(attributedString: attributedString())
        // An empty last line is measured only once something is on it.
        if string.isEmpty || string.last?.isNewline == true {
            words.append(NSAttributedString(string: " ", attributes: typingAttributes))
        }
        return min(max(words.size(fitting: width, tallest: tallest).height, Self.height(ofLines: 1)), tallest)
    }
}

/// A field over sample words, for the previews: "@" and Return put a token in.
private struct TokenFieldSample: View {
    @State var text: TokenText
    @State private var word: TypedWord?
    @State private var isFocused = true
    @State private var editor = TokenEditor()

    var body: some View {
        TokenField(
            "Ask anything, @ to use something", text: $text, word: $word, isFocused: $isFocused, editor: editor,
            onKey: take
        ) { token, remove in
            [.action("Open \(token.title)") {}, .divider, .action("Remove", run: remove)]
        }
        .padding(Spacing.medium)
        .floatingSurface(cornerRadius: Radius.composer)
        .padding(Spacing.large)
    }

    private func take(_ key: TokenFieldKey) -> Bool {
        guard key == .accept, let word else { return false }
        editor.insert(Self.atlas, replacing: word.range)
        return true
    }

    static let atlas = TextToken(id: "atlas", title: "Atlas", systemImage: "folder")
    static let review = TextToken(id: "review", title: "Weekly Review", systemImage: "text.document")
    static let long = TextToken(
        id: "long", title: "Quarterly planning with the harbor and warehouse teams", systemImage: "waveform")
    static let sentence = TokenText([
        .text("Follow "), .token(review), .text(" for "), .token(atlas), .text(", and compare it with "),
        .token(long), .text(" before Thursday. Then say what slipped."),
    ])
}

#Preview("Token field", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    VStack(spacing: .zero) {
        TokenFieldSample(text: TokenText())
        TokenFieldSample(text: TokenFieldSample.sentence)
        TokenFieldSample(text: TokenText(String(repeating: "A line of the message.\n", count: 14)))
    }
    .background(Palette.page)
}

#Preview("Token field, narrow", traits: .fixedLayout(width: Layout.sheetWidth, height: Layout.previewShort)) {
    TokenFieldSample(text: TokenFieldSample.sentence).background(Palette.page)
}
