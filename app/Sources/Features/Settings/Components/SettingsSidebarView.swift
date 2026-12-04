import Client
import SwiftUI
import UI

/// The sidebar while Settings is open: Back to App (Esc), then the panes in their groups with their art.
struct SettingsSidebarView: View {
    @Bindable var model: SettingsViewModel
    let onBack: () -> Void

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                Button(action: onBack) {
                    Row(String(localized: "Back to App"), systemImage: "chevron.left") { KeyCaps(["esc"]) }
                }
                .buttonStyle(.plain)
                .keyboardShortcut(.cancelAction)
                ForEach(SettingsViewModel.groups, id: \.title) { group in
                    Text(group.title)
                        .font(Typography.caption)
                        .foregroundStyle(Palette.tertiaryText)
                        .padding(.horizontal, Spacing.snug)
                        .padding(.top, Spacing.medium)
                        .padding(.bottom, Spacing.xSmall)
                    ForEach(group.panes) { pane in
                        Button {
                            model.pane = pane
                        } label: {
                            Row(pane.title, glyph: .art(pane.art), isSelected: model.pane == pane)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding(.horizontal, Spacing.small)
        }
        .scrollIndicators(.never)
        .scrollEdgeFade()
    }
}
