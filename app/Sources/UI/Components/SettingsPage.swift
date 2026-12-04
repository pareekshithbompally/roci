import SwiftUI

/// A settings page on the page ground, scrolling: a pane's top level led by its `PaneHeader`, or a page drilled into
/// from a pane led by its title (docs/design-system.md §5).
public struct SettingsPage<Content: View>: View {
    private let header: PaneHeader?
    private let title: String?
    private let failure: String?
    private let content: Content

    /// A pane's top level, under its header; `failure` is the pane's last failed action, shown under the header.
    public init(header: PaneHeader, failure: String? = nil, @ViewBuilder content: () -> Content) {
        self.header = header
        title = nil
        self.failure = failure
        self.content = content()
    }

    /// A page drilled into from a pane, under its title.
    public init(_ title: String, failure: String? = nil, @ViewBuilder content: () -> Content) {
        header = nil
        self.title = title
        self.failure = failure
        self.content = content()
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Layout.sectionGap) {
                if let header { header }
                if let title { Text(title).font(Typography.title2) }
                if let failure { FailureNote(failure) }
                content
            }
            .frame(maxWidth: Layout.settingsColumn, alignment: .leading)
            .padding(Layout.sectionGap)
            .frame(maxWidth: .infinity)
        }
        .scrollEdgeFade(top: Layout.pageScrollFade, bottom: Layout.scrollFade)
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
