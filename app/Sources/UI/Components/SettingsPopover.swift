import SwiftUI

/// A settings row's value that opens a popover to edit it, so the row and what holds it keep their size.
public struct SettingsPopover<Panel: View>: View {
    private let title: String
    private let value: String
    private let onClose: () -> Void
    private let panel: () -> Panel
    @State private var isOpen = false

    /// `title`: the setting, for VoiceOver.
    public init(
        _ title: String, value: String, onClose: @escaping () -> Void = {}, @ViewBuilder panel: @escaping () -> Panel
    ) {
        self.title = title
        self.value = value
        self.onClose = onClose
        self.panel = panel
    }

    public var body: some View {
        Button {
            isOpen = true
        } label: {
            Text(value).lineLimit(1).truncationMode(.tail)
        }
        .tint(Palette.primaryText)
        .frame(maxWidth: Layout.settingsField, alignment: .trailing)
        .help(value)
        .accessibilityLabel(title)
        .accessibilityValue(value)
        .anchoredPopover(isPresented: $isOpen, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: Spacing.medium, content: panel)
                .frame(width: Layout.settingsField, alignment: .leading)
                .padding(Spacing.large)
                // A form's row sets its value's text from the right; the popover's reads from the left.
                .multilineTextAlignment(.leading)
                .tint(Palette.accent)
        }
        .onChange(of: isOpen) { _, isOpen in
            if !isOpen { onClose() }
        }
    }
}

#Preview("SettingsPopover", traits: .sizeThatFitsLayout) {
    SettingsSection {
        SettingsRow("Names") {
            SettingsPopover("Names", value: "Priya, Atlas", onClose: {}) { Text(verbatim: "Priya") }
        }
    }
    .frame(width: Layout.sheetWidth)
    .padding(Spacing.large)
}
