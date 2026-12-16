import Client
import SwiftUI
import UI

/// The panes in the sidebar while Settings is open, in their groups with their art. The sidebar holds Back to App
/// above them, fixed.
struct SettingsSidebarView: View {
    @Bindable var model: SettingsViewModel

    var body: some View {
        ForEach(SettingsViewModel.groups, id: \.title) { group in
            if let title = group.title {
                SidebarSectionLabel(title)
            } else {
                Spacer().frame(height: Spacing.medium)
            }
            ForEach(group.panes) { pane in
                Button {
                    model.pane = pane
                } label: {
                    Row(pane.title, glyph: .art(pane.art), isSelected: model.pane == pane)
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("settings-pane-\(pane.rawValue)")
            }
        }
    }
}
