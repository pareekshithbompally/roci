#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// The sidebar while Settings is open: the user's own card, then the panes in their groups with their art.
    struct SettingsSidebarView: View {
        @Bindable var model: SettingsViewModel

        var body: some View {
            Button {
                model.pane = .you
            } label: {
                Row(
                    model.you.detail?.entity.name ?? PeopleCopy.you, detail: HighlightedText(text: PeopleCopy.yourCard),
                    glyph: .person(model.you.detail?.entity.name ?? PeopleCopy.you), isSelected: model.pane == .you
                ) { EmptyView() }
            }
            .buttonStyle(.plain)
            .accessibilityIdentifier("settings-pane-\(SettingsPane.you.rawValue)")
            .task { await model.you.follow() }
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
#endif
