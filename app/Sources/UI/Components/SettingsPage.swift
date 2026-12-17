import SwiftUI

/// A settings page on the page ground, scrolling: a pane's top level led by its `PaneHeader`, or a page drilled into
/// from a pane, its title in the toolbar beside Back, as System Settings has it (docs/design-system.md §5).
public struct SettingsPage<Content: View>: View {
    private let header: PaneHeader?
    private let title: String?
    private let failure: String?
    private let isLoading: Bool
    private let empty: ListNote?
    private let content: Content

    /// A pane's top level, under its header; `failure` under the header; a first load as placeholders (`LoadingGate`).
    public init(
        header: PaneHeader, failure: String? = nil, isLoading: Bool = false, @ViewBuilder content: () -> Content
    ) {
        self.header = header
        title = nil
        empty = nil
        self.failure = failure
        self.isLoading = isLoading
        self.content = content()
    }

    /// A page drilled into from a pane, `title` in the toolbar; `empty`, while there is nothing to set, centred on the
    /// page in the content's place, as a list screen's is.
    public init(
        _ title: String, failure: String? = nil, isLoading: Bool = false, empty: ListNote? = nil,
        @ViewBuilder content: () -> Content
    ) {
        header = nil
        self.title = title
        self.empty = empty
        self.failure = failure
        self.isLoading = isLoading
        self.content = content()
    }

    public var body: some View {
        if let title { Page(title: title) { page } } else { page }
    }

    // The settings or the empty note, one crossfade (docs/UI.md §7).
    private var page: some View {
        ZStack {
            if let empty, !isLoading {
                VStack(spacing: .zero) {
                    if let failure {
                        FailureNote(failure)
                            .frame(maxWidth: Layout.settingsColumn, alignment: .leading)
                            .padding([.horizontal, .top], Layout.sectionGap)
                    }
                    empty.frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                .transition(.opacity)
            } else {
                settings.transition(.opacity)
            }
        }
        .motion(Motion.standard, value: empty != nil && !isLoading)
        .background(Palette.page)
    }

    private var settings: some View {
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
    }
}

#Preview("Empty page", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    SettingsPage("Model Tuning", empty: ListNote("No models", systemImage: "cpu", message: "Download one first.")) {
        EmptyView()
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
