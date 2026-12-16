import SwiftUI

/// A settings text field that saves what was typed: on Return, when focus leaves it, and when its page closes, as the
/// old app saved as you typed (docs/design-system.md §5). It shows the saved value until edited; `commit` gets the new
/// text only when it differs. `lines` > 1 makes it a multi-line field, at least that tall, that grows as it is typed.
public struct CommitField: View {
    /// `bordered`: a box of its own (a key, an address). `plain`: written on the row itself (a name, instructions).
    public enum Style { case bordered, plain }

    private let placeholder: String
    private let text: String
    private let style: Style
    private let secure: Bool
    private let lines: Int
    private let commit: (String) -> Void
    @State private var draft = ""
    @FocusState private var focused: Bool

    public init(
        _ placeholder: String, text: String, style: Style = .bordered, secure: Bool = false, lines: Int = 1,
        commit: @escaping (String) -> Void
    ) {
        self.placeholder = placeholder
        self.text = text
        self.style = style
        self.secure = secure
        self.lines = lines
        self.commit = commit
    }

    public var body: some View {
        styledField
            .focused($focused)
            .onSubmit(save)
            .onChange(of: focused) { _, now in if !now { save() } }
            .onDisappear(perform: save)
            .onAppear { draft = text }
            .onChange(of: text) { _, saved in if !focused { draft = saved } }
    }

    @ViewBuilder private var styledField: some View {
        switch style {
        case .bordered: field.textFieldStyle(.roundedBorder)
        case .plain: field.textFieldStyle(.plain).font(Typography.body)
        }
    }

    @ViewBuilder private var field: some View {
        if secure {
            SecureField(placeholder, text: $draft)
        } else if lines > 1 {
            TextField(placeholder, text: $draft, axis: .vertical).lineLimit(lines...)
        } else {
            TextField(placeholder, text: $draft)
        }
    }

    private func save() {
        guard draft != text else { return }
        commit(draft)
    }
}

#Preview("Commit fields") {
    VStack(alignment: .leading, spacing: Spacing.small) {
        CommitField("Insert API Key", text: "", secure: true) { _ in }
        CommitField("http://localhost:", text: "http://localhost:11434") { _ in }
        CommitField("About you", text: "I lead the payments team.", style: .plain, lines: 3) { _ in }
    }
    .frame(width: Layout.settingsField)
    .padding(Spacing.large)
    .background(Palette.page)
}
