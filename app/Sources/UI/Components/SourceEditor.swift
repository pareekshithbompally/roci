import SwiftUI

/// Source text to edit (JSON, a prompt, a page's HTML): monospaced on the system's editor, coloured by `language`
/// as code blocks are, with Copy on hover.
public struct SourceEditor: View {
    @Binding private var text: String
    private let language: String?
    private let placeholder: String?
    /// The text as the editor holds it, with its colours, and the caret in it.
    @State private var shown: AttributedString
    @State private var selection = AttributedTextSelection()
    @State private var isHovered = false

    public init(text: Binding<String>, language: String? = nil, placeholder: String? = nil) {
        _text = text
        self.language = language
        self.placeholder = placeholder
        let code = text.wrappedValue
        _shown = State(initialValue: CodeHighlighter.cached(code, language: language) ?? AttributedString(code))
    }

    public var body: some View {
        TextEditor(text: $shown, selection: $selection)
            .attributedTextFormattingDefinition(CodeAttributes.self)
            .font(Typography.code)
            .foregroundStyle(Palette.primaryText)
            .scrollContentBackground(.hidden)
            .padding(Spacing.small)
            .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
            .overlay(alignment: .topLeading) {
                if let placeholder, text.isEmpty {
                    Text(verbatim: placeholder)
                        .font(Typography.code).foregroundStyle(Palette.tertiaryText)
                        .padding(Spacing.medium).allowsHitTesting(false)
                }
            }
            .overlay(alignment: .topTrailing) {
                CopyButton(text)
                    .background(Palette.raised, in: .rect(cornerRadius: Radius.small))
                    .padding(Spacing.small)
                    .shownOnHover(isHovered)
                    .opacity(text.isEmpty ? 0 : 1)
            }
            .onHover { isHovered = $0 }
            .onChange(of: shown) { keep() }
            .onChange(of: text) { take() }
            .task(id: text) { await color() }
    }

    /// What was typed goes to the owner of the text.
    private func keep() {
        let typed = String(shown.characters)
        if typed != text { text = typed }
    }

    /// Text set from outside (another file, a reset) replaces what the editor holds.
    private func take() {
        guard String(shown.characters) != text else { return }
        shown = AttributedString(text)
        selection = AttributedTextSelection()
    }

    /// Colours the text once typing pauses, the caret kept where it is.
    private func color() async {
        guard language != nil, (try? await Task.sleep(for: Motion.searchDebounce)) != nil,
            let colored = await CodeHighlighter.colored(text, language: language),
            String(shown.characters) == String(colored.characters)
        else { return }
        shown.transform(updating: &selection) { held in
            held.foregroundColor = nil
            var start = held.startIndex
            for run in colored.runs {
                let end = held.unicodeScalars.index(start, offsetBy: colored.unicodeScalars[run.range].count)
                if let color = run.foregroundColor { held[start..<end].foregroundColor = color }
                start = end
            }
        }
    }
}

/// All the editor keeps of a text's look: code's colours, never a pasted font, size or weight.
private struct CodeAttributes: AttributeScope {
    let foregroundColor: AttributeScopes.SwiftUIAttributes.ForegroundColorAttribute
}

#Preview("SourceEditor", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    @Previewable @State var filled = "<h1>Orbit</h1>\n<p>A planet sweeps equal areas in equal times.</p>"
    @Previewable @State var empty = ""
    VStack(spacing: Spacing.large) {
        SourceEditor(text: $filled, language: "html")
        SourceEditor(text: $empty, placeholder: #"{ "server-name": { "type": "http" } }"#)
    }
    .padding(Spacing.large)
}
