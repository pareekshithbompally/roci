import SwiftUI

/// One setting: its title and an optional detail on the left, its control on the right, at least 44 high
/// (docs/design-system.md §5).
public struct SettingsRow<Accessory: View>: View {
    private let title: String
    private let detail: String?
    private let glyph: Glyph?
    private let accessory: Accessory
    @Environment(\.redactionReasons) private var redaction

    public init(_ title: String, detail: String? = nil, glyph: Glyph? = nil, @ViewBuilder accessory: () -> Accessory) {
        self.title = title
        self.detail = detail
        self.glyph = glyph
        self.accessory = accessory()
    }

    public var body: some View {
        HStack(spacing: Spacing.snug) {
            glyph?.view(size: IconSize.medium, tint: Palette.secondaryText)
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(title).font(Typography.body).foregroundStyle(Palette.primaryText)
                if let detail {
                    Text(detail).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
            }
            Spacer(minLength: Spacing.large)
            // Redaction greys text but not controls: a loading row hides its control's value behind a bar of its size,
            // so no switch or menu shows a default that then flips (docs/design-system.md §6).
            if redaction.contains(.placeholder) {
                accessory.hidden().overlay { Capsule().fill(Palette.pressed) }
            } else {
                accessory
            }
        }
        .padding(.horizontal, Spacing.medium)
        .padding(.vertical, Spacing.small)
        .frame(minHeight: Control.settingsRow)
    }
}

extension SettingsRow where Accessory == EmptyView {
    public init(_ title: String, detail: String? = nil, glyph: Glyph? = nil) {
        self.init(title, detail: detail, glyph: glyph) { EmptyView() }
    }
}

#Preview("Settings rows") {
    SettingsSection {
        SettingsRow("Plain")
        SettingsRow("With detail", detail: "A second line explains it.")
        SettingsRow("With a logo", glyph: .logo("anthropic")) { StatusBadge("On", tone: .success) }
        SettingsRow("Switch") { Toggle("Switch", isOn: .constant(false)).settingsSwitch() }
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
