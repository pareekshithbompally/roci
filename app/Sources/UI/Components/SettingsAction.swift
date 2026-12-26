import SwiftUI

/// A settings row that is itself an action, its title in copper or red for a destructive one.
public struct SettingsAction: View {
    private let title: String
    private let busyTitle: String?
    private let glyph: Glyph?
    private let role: ButtonRole?
    private let isBusy: Bool
    private let action: () -> Void

    public init(
        _ title: String, glyph: Glyph? = nil, role: ButtonRole? = nil, isBusy: Bool = false, busyTitle: String? = nil,
        action: @escaping () -> Void
    ) {
        self.title = title
        self.glyph = glyph
        self.busyTitle = busyTitle
        self.role = role
        self.isBusy = isBusy
        self.action = action
    }

    public var body: some View {
        Button(role: role, action: action) {
            HStack(spacing: Spacing.snug) {
                glyph?.view(style: .tile, tint: Palette.accent)
                Text(isBusy ? busyTitle ?? title : title)
                    .font(Typography.body)
                    .foregroundStyle(role == .destructive ? Palette.failure : Palette.accent)
                Spacer(minLength: 0)
                if isBusy { ProgressView().controlSize(.small) }
            }
            .padding(.horizontal, Spacing.medium)
            .frame(minHeight: Control.settingsRow)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .disabled(isBusy)
    }
}

#Preview("Settings actions") {
    SettingsSection {
        SettingsAction("Add Server") {}
        SettingsAction("Add API Key", glyph: .logo("groq")) {}
        SettingsAction("Rebuild All", isBusy: true, busyTitle: "Rebuilding…") {}
        SettingsAction("Delete All Memories…", role: .destructive) {}
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
