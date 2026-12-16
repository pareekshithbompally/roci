import SwiftUI

/// A settings row the user writes in: its title, then the text on the card itself, full width with no box, growing as
/// it is typed (docs/design-system.md §5). Saves as `CommitField` does; `title` is nil when the section's says it.
public struct SettingsTextRow: View {
    private let title: String?
    private let placeholder: String
    private let text: String
    private let lines: Int
    private let commit: (String) -> Void

    /// `lines`: the least it shows.
    public init(
        _ title: String? = nil, placeholder: String, text: String, lines: Int = 2,
        commit: @escaping (String) -> Void
    ) {
        self.title = title
        self.placeholder = placeholder
        self.text = text
        self.lines = lines
        self.commit = commit
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Spacing.xSmall) {
            if let title { Text(title).font(Typography.body).foregroundStyle(Palette.primaryText) }
            CommitField(placeholder, text: text, style: .plain, lines: lines, commit: commit)
                .accessibilityLabel(title ?? placeholder)
        }
        .padding(.horizontal, Spacing.medium)
        .padding(.vertical, Spacing.snug)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

#Preview("Settings text rows") {
    SettingsSection("About You", footer: "Roci uses this in chat and summaries.") {
        SettingsRow("Name") {
            CommitField("What Roci calls you", text: "Priya", style: .plain) { _ in }
                .multilineTextAlignment(.trailing)
        }
        SettingsTextRow("Your Work", placeholder: "Your role, your team", text: "I lead the payments team.") { _ in }
        SettingsTextRow(placeholder: "For example: Use metric units.", text: "", lines: 3) { _ in }
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
