import SwiftUI

/// Changes a `TokenField`'s text at its caret from outside it, each a step ⌘Z takes back.
@MainActor public final class TokenEditor {
    weak var view: TokenTextView?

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
