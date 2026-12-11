import SwiftUI

/// A page's callout about where something stands: symbol or spinner, title, a line, its actions, on its tone's tint.
public struct Notice: View {
    private let title: String
    private let message: String?
    private let systemImage: String
    private let tone: StatusBadge.Tone
    private let isWorking: Bool
    private let action: PageAction?
    private let secondaryAction: PageAction?

    /// `secondaryAction`: a second choice before `action` (the recording check's Stop beside Keep).
    public init(
        _ title: String, message: String? = nil, systemImage: String, tone: StatusBadge.Tone = .neutral,
        isWorking: Bool = false, action: PageAction? = nil, secondaryAction: PageAction? = nil
    ) {
        self.title = title
        self.message = message
        self.systemImage = systemImage
        self.tone = tone
        self.isWorking = isWorking
        self.action = action
        self.secondaryAction = secondaryAction
    }

    public var body: some View {
        HStack(spacing: Spacing.medium) {
            Group {
                if isWorking {
                    ProgressView().controlSize(.small)
                } else {
                    Image(systemName: systemImage).foregroundStyle(tone.color)
                }
            }
            .frame(width: IconSize.rowGlyph)
            VStack(alignment: .leading, spacing: Spacing.hairline) {
                Text(title).font(Typography.section).foregroundStyle(Palette.primaryText)
                if let message {
                    Text(message).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let secondaryAction {
                Button(action: secondaryAction.action) { Text(secondaryAction.title) }
                    .action(.secondary)
            }
            if let action {
                Button(action: action.action) { Text(action.title) }
                    .action(.primary)
            }
        }
        .padding(Spacing.medium)
        .background(tone.color.opacity(StatusBadge.Tone.tintStrength), in: .rect(cornerRadius: Radius.card))
        .accessibilityElement(children: .combine)
    }
}

#Preview("Notices", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewTall)) {
    VStack(spacing: Spacing.medium) {
        Notice(
            "Transcribing 2/5", message: "Turning the recording into text. The summary follows.",
            systemImage: "text.bubble", tone: .active, isWorking: true, action: PageAction("Cancel") {})
        Notice(
            "Not summarized", message: "The transcript is saved. The summary has not been written yet.",
            systemImage: "doc.text", tone: .warning, action: PageAction("Summarize") {})
        Notice(
            "Couldn't summarize", message: "No summary model is set up.", systemImage: "exclamationmark.triangle",
            tone: .failure, action: PageAction("Set up AI") {})
    }
    .padding(Layout.sectionGap)
    .frame(maxHeight: .infinity, alignment: .top)
    .background(Palette.page)
}
