import SwiftUI

/// A settings row that opens a page of its own: the row, an optional value or status before a chevron
/// (docs/design-system.md §5). Pushes `value` on the pane's navigation stack.
public struct SettingsLink<Value: Hashable, Trailing: View>: View {
    private let value: Value
    private let title: String
    private let detail: String?
    private let glyph: Glyph?
    private let trailing: Trailing

    public init(
        _ title: String, detail: String? = nil, glyph: Glyph? = nil, value: Value,
        @ViewBuilder trailing: () -> Trailing
    ) {
        self.value = value
        self.title = title
        self.detail = detail
        self.glyph = glyph
        self.trailing = trailing()
    }

    public var body: some View {
        NavigationLink(value: value) {
            SettingsRow(title, detail: detail, glyph: glyph) {
                trailing
                Image(systemName: "chevron.right")
                    .font(.system(size: IconSize.xSmall))
                    .foregroundStyle(Palette.tertiaryText)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}

extension SettingsLink where Trailing == EmptyView {
    public init(_ title: String, detail: String? = nil, glyph: Glyph? = nil, value: Value) {
        self.init(title, detail: detail, glyph: glyph, value: value) { EmptyView() }
    }
}

#Preview("Settings links") {
    NavigationStack {
        SettingsSection {
            SettingsLink("Prompts", glyph: .symbol("text.bubble"), value: 1)
            SettingsLink("Speech & Vocabulary", glyph: .symbol("waveform"), value: 2) { SettingsValue("12 terms") }
        }
        .frame(width: Layout.settingsColumn)
        .padding(Spacing.large)
    }
    .background(Palette.page)
}
