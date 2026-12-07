import SwiftUI

/// A settings text field that saves what was typed: on Return, when focus leaves it, and when its page closes, as the
/// old app saved as you typed (docs/design-system.md §5). It shows the saved value until edited; `commit` gets the new
/// text only when it differs. `lines` > 1 makes it a multi-line field that grows to that many lines.
public struct CommitField: View {
    private let placeholder: String
    private let text: String
    private let secure: Bool
    private let lines: Int
    private let commit: (String) -> Void
    @State private var draft = ""
    @FocusState private var focused: Bool

    public init(
        _ placeholder: String, text: String, secure: Bool = false, lines: Int = 1,
        commit: @escaping (String) -> Void
    ) {
        self.placeholder = placeholder
        self.text = text
        self.secure = secure
        self.lines = lines
        self.commit = commit
    }

    public var body: some View {
        field
            .textFieldStyle(.roundedBorder)
            .focused($focused)
            .onSubmit(save)
            .onChange(of: focused) { _, now in if !now { save() } }
            .onDisappear(perform: save)
            .onAppear { draft = text }
            .onChange(of: text) { _, saved in if !focused { draft = saved } }
    }

    @ViewBuilder private var field: some View {
        if secure {
            SecureField(placeholder, text: $draft)
        } else if lines > 1 {
            TextField(placeholder, text: $draft, axis: .vertical).lineLimit(lines, reservesSpace: true)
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
        CommitField("About you", text: "I lead the payments team.", lines: 3) { _ in }
    }
    .frame(width: Layout.settingsField)
    .padding(Spacing.large)
    .background(Palette.page)
}
