import SwiftUI

/// A page's callout about where something stands: glyph or spinner, title, a line, its actions, on its tone's tint.
public struct Notice: View {
    private let title: String
    private let message: String?
    private let glyph: Glyph
    private let tone: StatusBadge.Tone
    private let isWorking: Bool
    private let action: PageAction?
    private let actionRole: ActionRole
    private let secondaryAction: PageAction?
    @Environment(\.dynamicTypeSize) private var typeSize

    /// `actionRole`: how prominent `action` is; `secondaryAction`: a second choice before it (the recording check's Stop
    /// beside Keep).
    public init(
        _ title: String, message: String? = nil, glyph: Glyph, tone: StatusBadge.Tone = .neutral,
        isWorking: Bool = false, action: PageAction? = nil, actionRole: ActionRole = .primary,
        secondaryAction: PageAction? = nil
    ) {
        self.title = title
        self.message = message
        self.glyph = glyph
        self.tone = tone
        self.isWorking = isWorking
        self.action = action
        self.actionRole = actionRole
        self.secondaryAction = secondaryAction
    }

    /// A notice led by an SF Symbol.
    public init(
        _ title: String, message: String? = nil, systemImage: String, tone: StatusBadge.Tone = .neutral,
        isWorking: Bool = false, action: PageAction? = nil, secondaryAction: PageAction? = nil
    ) {
        self.init(
            title, message: message, glyph: .symbol(systemImage), tone: tone, isWorking: isWorking, action: action,
            secondaryAction: secondaryAction)
    }

    public var body: some View {
        layout {
            if isWorking {
                ProgressView().controlSize(.small).frame(width: IconSize.rowGlyph)
            } else {
                glyph.view(style: .line, tint: tone.color)
            }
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
                    .action(actionRole)
            }
        }
        .padding(Spacing.medium)
        .background(tone.color.opacity(StatusBadge.Tone.tintStrength), in: .rect(cornerRadius: Radius.card))
        // The tint is see-through, and a page may scroll under it.
        .background(Palette.page, in: .rect(cornerRadius: Radius.card))
        .accessibilityElement(children: .combine)
    }

    /// One line; at the accessibility text sizes its parts stand under each other.
    private var layout: AnyLayout {
        typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: Spacing.medium))
            : AnyLayout(HStackLayout(spacing: Spacing.medium))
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
        Notice(
            "Can't reach Studio Mac", glyph: .connection(isConnected: false), action: PageAction("Try Again") {},
            actionRole: .secondary)
    }
    .padding(Layout.sectionGap)
    .frame(maxHeight: .infinity, alignment: .top)
    .background(Palette.page)
}
