import SwiftUI

/// A read-only value at a settings row's end (a size, a count, a version), quiet; `emphasized` for a total
/// (docs/design-system.md §5). Shows the pending mark until the value arrives.
public struct SettingsValue: View {
    private let text: String?
    private let emphasized: Bool

    public init(_ text: String?, emphasized: Bool = false) {
        self.text = text
        self.emphasized = emphasized
    }

    public var body: some View {
        Text(text ?? Self.pending)
            .font(Typography.body)
            .monospacedDigit()
            .foregroundStyle(emphasized ? Palette.primaryText : Palette.secondaryText)
    }

    /// Shown while a value loads, as the old app did.
    public static let pending = "—"
}

#Preview("Settings values") {
    SettingsSection {
        SettingsRow("Database") { SettingsValue("82.4 MB") }
        SettingsRow("Loading") { SettingsValue(nil) }
        SettingsRow("Total") { SettingsValue("1.2 GB", emphasized: true) }
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
