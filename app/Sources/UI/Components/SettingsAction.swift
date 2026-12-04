import SwiftUI

/// A settings row that is itself an action, its title in copper ("Add Server", "Rebuild All") or red for a destructive
/// one ("Delete All Memories…"); a busy title replaces it while it runs (docs/design-system.md §5).
public struct SettingsAction: View {
    private let title: String
    private let busyTitle: String?
    private let role: ButtonRole?
    private let isBusy: Bool
    private let action: () -> Void

    public init(
        _ title: String, role: ButtonRole? = nil, isBusy: Bool = false, busyTitle: String? = nil,
        action: @escaping () -> Void
    ) {
        self.title = title
        self.busyTitle = busyTitle
        self.role = role
        self.isBusy = isBusy
        self.action = action
    }

    public var body: some View {
        Button(role: role, action: action) {
            HStack {
                Text(isBusy ? busyTitle ?? title : title)
                    .font(Typography.body)
                    .foregroundStyle(role == .destructive ? Palette.failure : Palette.copper)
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
        SettingsAction("Rebuild All", isBusy: true, busyTitle: "Rebuilding…") {}
        SettingsAction("Delete All Memories…", role: .destructive) {}
    }
    .frame(width: Layout.settingsColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
