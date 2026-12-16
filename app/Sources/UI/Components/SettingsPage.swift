import SwiftUI

/// A settings page on the page ground, scrolling: a pane's top level led by its `PaneHeader`, or a page drilled into
/// from a pane, its title in the toolbar beside Back, as System Settings has it (docs/design-system.md §5).
public struct SettingsPage<Content: View>: View {
    private let header: PaneHeader?
    private let title: String?
    private let failure: String?
    private let isLoading: Bool
    private let content: Content

    /// A pane's top level, under its header; `failure` under the header; a first load as placeholders (`LoadingGate`).
    public init(
        header: PaneHeader, failure: String? = nil, isLoading: Bool = false, @ViewBuilder content: () -> Content
    ) {
        self.header = header
        title = nil
        self.failure = failure
        self.isLoading = isLoading
        self.content = content()
    }

    /// A page drilled into from a pane, `title` in the toolbar.
    public init(_ title: String, failure: String? = nil, isLoading: Bool = false, @ViewBuilder content: () -> Content) {
        header = nil
        self.title = title
        self.failure = failure
        self.isLoading = isLoading
        self.content = content()
    }

    public var body: some View {
        if let title { Page(title: title) { page } } else { page }
    }

    private var page: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Layout.sectionGap) {
                if let header { header }
                if let failure { FailureNote(failure) }
                // A first load: one placeholder section, then the content, inserted fresh so no control animates.
                LoadingGate(isLoading: isLoading) { show in
                    if show == .placeholder {
                        SettingsSection { SettingsPlaceholderRows() }
                    } else {
                        VStack(alignment: .leading, spacing: Layout.sectionGap) { content }
                    }
                }
            }
            .frame(maxWidth: Layout.settingsColumn, alignment: .leading)
            .padding(Layout.sectionGap)
            .frame(maxWidth: .infinity)
        }
        .scrollEdgeFade()
        .background(Palette.page)
    }
}

#Preview("Settings page", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    SettingsPage(header: PaneHeader(art: Art.pane("general"), title: "General", description: "How the app looks.")) {
        SettingsSection("Appearance", footer: "A footnote under the group.") {
            SettingsRow("Theme") { Text("System").font(Typography.body) }
            SettingsRow("Tool Activity") { Toggle("Tool Activity", isOn: .constant(true)).settingsSwitch() }
        }
    }
}
